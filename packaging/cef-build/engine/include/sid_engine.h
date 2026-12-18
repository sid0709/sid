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
#define SID_ENGINE_REVISION 6

// What `sid_engine_extension_action_run` answers.
#define SID_ACTION_FAILED (-1)            // no such page or extension, not on the UI thread, or the page has no action runner
#define SID_ACTION_DONE 0                 // nothing for Sid to show: `chrome.action.onClicked` was fired, or the click did nothing
#define SID_ACTION_SHOW_POPUP 1           // Sid shows the extension's popup page (`popup` in the snapshot)
#define SID_ACTION_TOGGLE_SIDE_PANEL 2    // the extension asked for its side panel (Sid has no engine support for one yet)

// What `sid_engine_extension_install` answers.
#define SID_INSTALL_FAILED 0      // no such page, not an extension id, a private profile, or not on the UI thread
#define SID_INSTALL_STARTED 1     // Chromium fetches it from the Chrome Web Store and installs it (or was already going to)
#define SID_INSTALL_INSTALLED 2   // the profile has it already

// What `sid_engine_extension_storage_read` and `sid_engine_extension_storage_write` answer.
#define SID_STORAGE_FAILED 0    // no such page or extension, an area other than "sync" or "local", a private profile, bad JSON, or
                                // not on the UI thread; `done` is never called
#define SID_STORAGE_STARTED 1   // the engine reads or writes, and calls `done` once on the UI thread when it has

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

// Installs extension `extension_id` from the Chrome Web Store into the profile of the page `browser_id` shows, as Chrome Sync installs
// an extension another device has: it becomes one of Chromium's pending installs (`PendingExtensionManager::AddFromSync`), the
// extension updater fetches it soon and installs it without a prompt. `version` is the version installed where Sid's sync or Chrome
// on this computer had it (may be empty): the extension gets its permissions at install only when the Store gives that version;
// otherwise it is installed and kept off until the person allows them, as in Chrome. Returns one of the SID_INSTALL_ values.
SID_ENGINE_EXPORT int sid_engine_extension_install(int browser_id, const char* extension_id, const char* version);

// Called once on CEF's UI thread when a read or a write of an extension's storage is over. `json` is, for a read, the area's items
// as a JSON object ({"key": <value>, ...}); for a write, "{}"; null when it failed. The text is the engine's and lives only during
// the call. `context` is what the caller passed.
typedef void (*sid_engine_storage_done)(void* context, const char* json);

// Reads every item in the storage area `area` ("sync" for chrome.storage.sync, "local" for chrome.storage.local) of the installed
// extension `extension_id`, in the profile of the page `browser_id` shows. Returns SID_STORAGE_STARTED and calls `done(context, json)`
// later, or SID_STORAGE_FAILED.
SID_ENGINE_EXPORT int sid_engine_extension_storage_read(int browser_id, const char* extension_id, const char* area,
                                                        sid_engine_storage_done done, void* context);

// Sets the items of `set_json` (a JSON object, or null or "" for none), then removes the keys of `remove_json` (a JSON array of
// strings, or null or "" for none), in the area, as `chrome.storage.<area>.set` and `.remove` do: the extension's
// `storage.onChanged` fires, and Chrome's quotas of the sync area apply. `done` may be null. Returns one of the SID_STORAGE_ values.
SID_ENGINE_EXPORT int sid_engine_extension_storage_write(int browser_id, const char* extension_id, const char* area,
                                                         const char* set_json, const char* remove_json,
                                                         sid_engine_storage_done done, void* context);

// The ids of the extensions whose sync area changed (by the extension itself, or by a write above) in the profile of the page
// `browser_id` shows, since the last call for that profile, as a JSON array (["<id>", ...], may be empty), or null. Sid reads these
// areas again. Free the text with `sid_engine_free_string`.
SID_ENGINE_EXPORT char* sid_engine_extension_storage_changes(int browser_id);

// A number that goes up with every change `sid_engine_extension_storage_changes` lists, in any profile: Sid reads it on its own tick
// and asks for the list only when it changed. 0 before the first change.
SID_ENGINE_EXPORT int sid_engine_extension_storage_serial(void);

// What extensions asked of their side panels with `chrome.sidePanel.open()` and `.close()` since the last call, oldest first, as a
// JSON array (may be empty), or null: [{"browser":<the id of the page it was asked for>,"extension":"<id>",
//   "path":"<the panel's page in the extension, as set for that tab; empty for a close>","open":true|false,
//   "kind":"panel"|"activate"}, ...]. A page of Sid's has no side panel of Chrome's window, so the engine keeps the request and Sid
// shows (or closes) its own panel. Since revision 6 the list also carries "activate": an extension asked for the page to be the one
// in front (`chrome.tabs.update` with `active`), which Sid chooses for its windows. Free the text with `sid_engine_free_string`.
SID_ENGINE_EXPORT char* sid_engine_extension_side_panel_requests(void);

// A number that goes up with every request `sid_engine_extension_side_panel_requests` lists: Sid reads it on its own tick and asks
// for the list only when it changed. 0 before the first request.
SID_ENGINE_EXPORT int sid_engine_extension_side_panel_serial(void);

// The page of extension `extension_id`'s side panel for the page `browser_id` shows: the path `chrome.sidePanel.setOptions` set for
// that tab, else the extension's own; null when it has none there or turned it off. Sid opens this page when the extension's button
// asks for the panel (SID_ACTION_TOGGLE_SIDE_PANEL). Free the text with `sid_engine_free_string`.
SID_ENGINE_EXPORT char* sid_engine_extension_side_panel_path(int browser_id, const char* extension_id);

// The keys `key_code` (a Windows virtual key code, as CefKeyEvent::windows_key_code) with these modifiers (each 0 or 1) were pressed
// on the page `browser_id` shows. When they are an enabled extension's shortcut (`chrome.commands`, as Chromium assigned it), answers
// {"extension":"<id>","command":"<name>","action":true|false}: a named command was run as Chrome runs it (`activeTab` granted on the
// page, `chrome.commands.onCommand` fired with the page's tab, as a user gesture); the command that presses the extension's button
// ("action": true) was not, Sid presses the button itself. Null when they are no extension's. Free the text with
// `sid_engine_free_string`.
SID_ENGINE_EXPORT char* sid_engine_extension_key(int browser_id, int key_code, int shift, int control, int alt, int command);

// Sid's window `window` (a number Sid gives each of its windows, above 0) shows the pages `browser_ids` (`count` of them, in the order
// of its tab strip), `active_browser_id` in front, and has the keyboard focus (`focused` 1) or not. Extensions then see it as one
// normal window of Chrome's with those tabs (`chrome.windows`, `chrome.tabs`: window id, index, active, `currentWindow`,
// `lastFocusedWindow`), and get `tabs.onActivated` when the page in front changes and `windows.onFocusChanged` when the window takes
// the focus; a page of Sid's is otherwise a popup window of its own to Chromium. `count` 0 forgets the window. Returns 1, or 0 when
// not on the UI thread or for a bad argument.
SID_ENGINE_EXPORT int sid_engine_window_layout(int window, const int* browser_ids, int count, int active_browser_id, int focused);

// Frees a string the engine returned.
SID_ENGINE_EXPORT void sid_engine_free_string(char* text);

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SID_ENGINE_H_

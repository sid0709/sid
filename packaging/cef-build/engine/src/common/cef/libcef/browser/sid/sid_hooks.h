// Sid's changes to CEF: the functions Chromium's own files call (patches/common/chromium/extension_current_window.patch,
// extension_storage_changes.patch and extension_side_panel.patch). Plain C++
// and a forward declaration each: the whole of what those files know of Sid.

#ifndef CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_
#define CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_

#include <string>

namespace content {
class BrowserContext;
class WebContents;
}  // namespace content

namespace extensions {
class WindowController;
}  // namespace extensions

namespace sid {

// An extension's popup page that Sid shows in a window of its own (`sid_engine_extension_popup_attach`) belongs to the window of the
// page it was opened for. The extension's calls from the popup that mean "the current window" are answered with this window's
// controller. Returns null for every other page, which keeps Chromium's own answer.
extensions::WindowController* PopupOwnerWindowController(content::WebContents* sender);

// An extension's storage changed in `context` (patches/common/chromium/extension_storage_changes.patch, from
// `StorageFrontend::OnSettingsChanged`). Sid keeps the ids of the extensions whose sync area changed, for
// `sid_engine_extension_storage_changes` (sid_extension_storage.cc).
void OnExtensionStorageChanged(content::BrowserContext* context, const std::string& extension_id, bool sync_area);

// An extension asked for its side panel with `chrome.sidePanel.open()` (patches/common/chromium/extension_side_panel.patch, from
// `SidePanelService`), on the page `contents` shows or in the window `window`, with the page `path` it set. A page of CEF's has no side
// panel of Chrome's window: the request is kept for Sid, which shows the panel itself, and true is returned. False for any other page,
// which keeps Chromium's own answer. The Close functions do the same for `chrome.sidePanel.close()` (sid_extension_panels.cc).
bool OpenExtensionSidePanel(content::WebContents* contents, const std::string& extension_id, const std::string& path);
bool OpenExtensionSidePanelForWindow(extensions::WindowController* window, const std::string& extension_id, const std::string& path);
bool CloseExtensionSidePanel(content::WebContents* contents, const std::string& extension_id);
bool CloseExtensionSidePanelForWindow(extensions::WindowController* window, const std::string& extension_id);


}  // namespace sid

#endif  // CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_

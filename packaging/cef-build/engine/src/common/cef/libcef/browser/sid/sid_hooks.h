// Sid's changes to CEF: the functions Chromium's own files call (patches/common/chromium/extension_current_window.patch,
// extension_storage_changes.patch, extension_side_panel.patch and extension_windows.patch). Plain C++
// and a forward declaration each: the whole of what those files know of Sid.

#ifndef CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_
#define CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_

#include <optional>
#include <string>
#include <vector>

class BrowserWindowInterface;
class Profile;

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

// Sid's windows as extensions see them (patches/common/chromium/extension_windows.patch, sid_extension_windows.cc): a page of Sid's
// is a tab of the window of Sid's that shows it, at its place in Sid's tab strip, and that window is a normal window of Chrome's.
struct SidTab {
  int window_id;  // the extension window id of Sid's window
  int index;      // the page's place in it
  bool active;    // the page in front of it
};

// Where the page `contents` is among Sid's windows; nullopt for a page Sid has not placed (Chromium's own answer stays).
std::optional<SidTab> SidTabOf(const content::WebContents* contents);

// The pages of Sid's window `window_id`, in order, and the index of the one in front (-1 when none); empty for any other window id.
std::vector<content::WebContents*> SidWindowPages(int window_id, int* active_index);

// Whether Sid's window `window_id` has the keyboard focus.
bool SidWindowFocused(int window_id);

// Whether Sid placed any page.
bool HasSidWindows();

// The browser window of the page in front of the window of Sid's that has the focus (else was focused last), in `context`; null
// when there is none.
BrowserWindowInterface* SidFocusedBrowser(content::BrowserContext* context);

// The window controller an extension's window id of Sid's acts through: that of the page in front of the window (a page is a browser
// of its own), in `profile` (or its private profile with `include_incognito`); null for any other window id.
extensions::WindowController* SidWindowController(int window_id, Profile* profile, bool include_incognito);

// An extension asked for the page `contents` shows to be the one in front (`chrome.tabs.update` with `active`): Sid is asked to show
// that tab (`sid_engine_extension_side_panel_requests`, kind "activate"), since Sid chooses the page in front of its windows.
void RequestSidTabActivation(content::WebContents* contents);

}  // namespace sid

#endif  // CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_

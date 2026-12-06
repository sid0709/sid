// Sid's changes to CEF: the functions Chromium's own files call (patches/common/chromium/extension_current_window.patch). Plain C++
// and a forward declaration each: the whole of what those files know of Sid.

#ifndef CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_
#define CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_

namespace content {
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

}  // namespace sid

#endif  // CEF_LIBCEF_BROWSER_SID_SID_HOOKS_H_

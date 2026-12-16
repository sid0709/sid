// Sid's changes to CEF: Sid's windows as extensions see them (include/sid_engine.h). Every page of Sid's is a browser of CEF's in a
// window of its own, so to Chromium's extension system each page was a popup window with one tab: `chrome.windows.getLastFocused`
// with its tabs found one tab (a tab saver saved one), `chrome.tabs.query({currentWindow: true})` the page itself, and nothing was a
// "normal" window. Sid owns its tab strips (browser-core keeps their order and selection); it tells the engine here which pages each
// of its windows shows, in which order, which is in front and which window has the focus, and patches/common/chromium/
// extension_windows.patch makes the window and tab APIs answer with that: one normal window per window of Sid's, with Sid's tabs.
//
// Everything here is called on CEF's UI thread. Nothing here draws.

#define SID_ENGINE_IMPLEMENTATION 1
#include "cef/libcef/browser/sid/sid_engine.h"
#include "cef/libcef/browser/sid/sid_hooks.h"

#include <map>
#include <optional>
#include <utility>
#include <vector>

#include "base/memory/scoped_refptr.h"
#include "base/no_destructor.h"
#include "base/values.h"
#include "cef/libcef/browser/browser_host_base.h"
#include "cef/libcef/browser/thread_util.h"
#include "chrome/browser/extensions/api/tabs/tabs_windows_api.h"
#include "chrome/browser/extensions/api/tabs/windows_event_router.h"
#include "chrome/browser/extensions/browser_extension_window_controller.h"
#include "chrome/browser/extensions/extension_tab_util.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/web_contents.h"
#include "extensions/browser/event_router.h"
#include "extensions/browser/extension_event_histogram_value.h"
#include "extensions/common/event_args.h"

namespace sid {

namespace {

// Where the window ids of Sid's windows start: far above Chromium's own (SessionID counts up from 1), so that none is both.
constexpr int kWindowIdBase = 0x20000000;

struct Window {
  std::vector<int> browsers;  // in the order of Sid's tab strip
  int active = 0;
  bool focused = false;
  int focus_order = 0;  // higher was focused later
};

std::map<int, Window>& Windows() {
  static base::NoDestructor<std::map<int, Window>> windows;
  return *windows;
}

int g_focus_counter = 0;

int BrowserIdOf(const content::WebContents* contents) {
  if (!contents) {
    return 0;
  }
  CefRefPtr<CefBrowserHostBase> browser = CefBrowserHostBase::GetBrowserForContents(contents);
  return browser ? browser->GetIdentifier() : 0;
}

content::WebContents* ContentsOf(int browser_id) {
  CefRefPtr<CefBrowserHostBase> browser = CefBrowserHostBase::GetBrowserForBrowserId(browser_id);
  return browser ? browser->GetWebContents() : nullptr;
}

// The live pages of `window`, in order, with the index of the one in front (or -1).
std::vector<content::WebContents*> LivePages(const Window& window, int* active_index) {
  std::vector<content::WebContents*> pages;
  if (active_index) {
    *active_index = -1;
  }
  for (int browser_id : window.browsers) {
    if (content::WebContents* contents = ContentsOf(browser_id)) {
      if (active_index && browser_id == window.active) {
        *active_index = static_cast<int>(pages.size());
      }
      pages.push_back(contents);
    }
  }
  return pages;
}

const Window* WindowWithId(int window_id) {
  auto found = Windows().find(window_id - kWindowIdBase);
  return found == Windows().end() ? nullptr : &found->second;
}

BrowserWindowInterface* BrowserWindowOf(content::WebContents* contents) {
  tabs::TabInterface* tab = contents ? tabs::TabInterface::MaybeGetFromContents(contents) : nullptr;
  return tab ? tab->GetBrowserWindowInterface() : nullptr;
}

void DispatchActivated(content::WebContents* contents, int window_id) {
  content::BrowserContext* context = contents->GetBrowserContext();
  extensions::EventRouter* router = extensions::EventRouter::Get(context);
  if (!router) {
    return;
  }
  auto args = base::MakeRefCounted<extensions::EventArgs>();
  base::DictValue info;
  info.Set("tabId", extensions::ExtensionTabUtil::GetTabId(contents));
  info.Set("windowId", window_id);
  args->data.Append(std::move(info));
  router->BroadcastEvent(std::make_unique<extensions::Event>(extensions::events::TABS_ON_ACTIVATED, "tabs.onActivated",
                                                             std::move(args), context));
  auto highlighted = base::MakeRefCounted<extensions::EventArgs>();
  base::DictValue select;
  base::ListValue ids;
  ids.Append(extensions::ExtensionTabUtil::GetTabId(contents));
  select.Set("tabIds", std::move(ids));
  select.Set("windowId", window_id);
  highlighted->data.Append(std::move(select));
  router->BroadcastEvent(std::make_unique<extensions::Event>(extensions::events::TABS_ON_HIGHLIGHTED, "tabs.onHighlighted",
                                                             std::move(highlighted), context));
}

void DispatchFocused(content::WebContents* contents) {
  BrowserWindowInterface* browser = BrowserWindowOf(contents);
  extensions::WindowController* controller =
      browser ? extensions::BrowserExtensionWindowController::From(browser) : nullptr;
  extensions::TabsWindowsAPI* api = extensions::TabsWindowsAPI::Get(contents->GetBrowserContext());
  if (controller && api && api->windows_event_router()) {
    api->windows_event_router()->OnActiveWindowChanged(controller);
  }
}

}  // namespace

std::optional<SidTab> SidTabOf(const content::WebContents* contents) {
  const int browser_id = BrowserIdOf(contents);
  if (!browser_id) {
    return std::nullopt;
  }
  for (const auto& [key, window] : Windows()) {
    int position = 0;
    for (int id : window.browsers) {
      if (!ContentsOf(id)) {
        continue;
      }
      if (id == browser_id) {
        return SidTab{kWindowIdBase + key, position, id == window.active};
      }
      position++;
    }
  }
  return std::nullopt;
}

std::vector<content::WebContents*> SidWindowPages(int window_id, int* active_index) {
  const Window* window = WindowWithId(window_id);
  if (!window) {
    if (active_index) {
      *active_index = -1;
    }
    return {};
  }
  return LivePages(*window, active_index);
}

bool SidWindowFocused(int window_id) {
  const Window* window = WindowWithId(window_id);
  return window && window->focused;
}

bool HasSidWindows() {
  return !Windows().empty();
}

BrowserWindowInterface* SidFocusedBrowser(content::BrowserContext* context) {
  const Window* best = nullptr;
  for (const auto& [key, window] : Windows()) {
    if (!best || window.focused > best->focused ||
        (window.focused == best->focused && window.focus_order > best->focus_order)) {
      int active_index = -1;
      std::vector<content::WebContents*> pages = LivePages(window, &active_index);
      if (active_index < 0 || pages[active_index]->GetBrowserContext() != context) {
        continue;
      }
      best = &window;
    }
  }
  if (!best) {
    return nullptr;
  }
  int active_index = -1;
  std::vector<content::WebContents*> pages = LivePages(*best, &active_index);
  return active_index < 0 ? nullptr : BrowserWindowOf(pages[active_index]);
}

extensions::WindowController* SidWindowController(int window_id, Profile* profile, bool include_incognito) {
  const Window* window = WindowWithId(window_id);
  if (!window || !profile) {
    return nullptr;
  }
  int active_index = -1;
  std::vector<content::WebContents*> pages = LivePages(*window, &active_index);
  if (pages.empty()) {
    return nullptr;
  }
  content::WebContents* front = pages[active_index >= 0 ? active_index : 0];
  BrowserWindowInterface* browser = BrowserWindowOf(front);
  extensions::WindowController* controller =
      browser ? extensions::BrowserExtensionWindowController::From(browser) : nullptr;
  if (!controller || !controller->profile()) {
    return nullptr;
  }
  Profile* owner = controller->profile();
  const bool matches = owner == profile ||
                       (include_incognito && owner->IsOffTheRecord() && owner->GetOriginalProfile() == profile);
  return matches ? controller : nullptr;
}

}  // namespace sid

extern "C" SID_ENGINE_EXPORT int sid_engine_window_layout(int window,
                                                         const int* browser_ids,
                                                         int count,
                                                         int active_browser_id,
                                                         int focused) {
  if (!CEF_CURRENTLY_ON_UIT() || window <= 0 || count < 0 || (count > 0 && !browser_ids)) {
    return 0;
  }
  auto& windows = sid::Windows();
  if (count == 0) {
    windows.erase(window);
    return 1;
  }
  sid::Window& entry = windows[window];
  const int previous_active = entry.active;
  const bool was_focused = entry.focused;
  entry.browsers.assign(browser_ids, browser_ids + count);
  entry.active = active_browser_id;
  entry.focused = focused != 0;
  if (entry.focused) {
    if (!was_focused) {
      entry.focus_order = ++sid::g_focus_counter;
    }
    // One window has the focus at a time.
    for (auto& [key, other] : windows) {
      if (key != window) {
        other.focused = false;
      }
    }
  }
  content::WebContents* active = sid::ContentsOf(active_browser_id);
  if (!active) {
    return 1;
  }
  if (active_browser_id != previous_active) {
    sid::DispatchActivated(active, sid::kWindowIdBase + window);
  }
  if (entry.focused && !was_focused) {
    sid::DispatchFocused(active);
  }
  return 1;
}

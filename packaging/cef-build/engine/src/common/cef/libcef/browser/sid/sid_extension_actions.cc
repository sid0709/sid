// Sid's changes to CEF: what an extension's toolbar button shows and does (include/sid_engine.h). Sid draws its own toolbar and
// shows an extension's popup page in a window of its own, so Chromium's toolbar, which keeps the badge, the title and the icon and
// runs a click, is never on screen. The state is Chromium's own (`ExtensionAction`), read from here, and a click is run by
// Chromium's own `ExtensionActionRunner`, so that `activeTab` and `chrome.action.onClicked` work as in Chrome.
//
// Everything here is called on CEF's UI thread. Nothing here draws.

#define SID_ENGINE_IMPLEMENTATION 1
#include "cef/libcef/browser/sid/sid_engine.h"
#include "cef/libcef/browser/sid/sid_hooks.h"

#include <stdlib.h>
#include <string.h>

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>

#include "base/base64.h"
#include "base/json/json_writer.h"
#include "base/memory/ref_counted_memory.h"
#include "base/no_destructor.h"
#include "base/values.h"
#include "cef/libcef/browser/browser_host_base.h"
#include "cef/libcef/browser/thread_util.h"
#include "chrome/browser/extensions/browser_extension_window_controller.h"
#include "chrome/browser/extensions/extension_action_dispatcher.h"
#include "chrome/browser/extensions/extension_action_runner.h"
#include "chrome/browser/extensions/extension_tab_util.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "extensions/browser/extension_action.h"
#include "extensions/browser/extension_action_manager.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/common/extension.h"
#include "ui/gfx/image/image.h"

namespace sid {

namespace {

// Goes up whenever any extension changes its action (`sid_engine_extension_action_serial`).
int g_action_serial = 0;

// The page of a CEF browser, or null when there is no such browser.
content::WebContents* WebContentsFor(int browser_id) {
  CefRefPtr<CefBrowserHostBase> browser = CefBrowserHostBase::GetBrowserForBrowserId(browser_id);
  return browser ? browser->GetWebContents() : nullptr;
}

char* CopyOf(const std::string& text) {
  char* copy = static_cast<char*>(malloc(text.size() + 1));
  if (!copy) {
    return nullptr;
  }
  memcpy(copy, text.c_str(), text.size() + 1);
  return copy;
}

const char* TypeName(extensions::ActionInfo::Type type) {
  switch (type) {
    case extensions::ActionInfo::Type::kAction:
      return "action";
    case extensions::ActionInfo::Type::kBrowser:
      return "browser_action";
    case extensions::ActionInfo::Type::kPage:
      return "page_action";
  }
  return "action";
}

// Counts every change to an extension's action in one profile. The dispatcher tells it when it goes away, and it lets go then.
class ActionWatcher : public extensions::ExtensionActionDispatcher::Observer {
 public:
  explicit ActionWatcher(extensions::ExtensionActionDispatcher* dispatcher) : dispatcher_(dispatcher) {
    dispatcher_->AddObserver(this);
  }
  ActionWatcher(const ActionWatcher&) = delete;
  ActionWatcher& operator=(const ActionWatcher&) = delete;
  ~ActionWatcher() override { Detach(); }

  bool attached() const { return dispatcher_ != nullptr; }

  // extensions::ExtensionActionDispatcher::Observer:
  void OnExtensionActionUpdated(extensions::ExtensionAction* extension_action,
                                content::WebContents* web_contents,
                                content::BrowserContext* browser_context) override {
    ++g_action_serial;
  }
  void OnShuttingDown() override { Detach(); }

 private:
  void Detach() {
    if (dispatcher_) {
      dispatcher_->RemoveObserver(this);
      dispatcher_ = nullptr;
    }
  }

  extensions::ExtensionActionDispatcher* dispatcher_;
};

// One watcher for each profile that a snapshot was asked for. A profile that went away leaves a detached watcher; a new profile at
// the same address replaces it.
void EnsureWatching(content::BrowserContext* context) {
  static base::NoDestructor<std::map<content::BrowserContext*, std::unique_ptr<ActionWatcher>>> watchers;
  std::unique_ptr<ActionWatcher>& slot = (*watchers)[context];
  if (slot && slot->attached()) {
    return;
  }
  if (extensions::ExtensionActionDispatcher* dispatcher = extensions::ExtensionActionDispatcher::Get(context)) {
    slot = std::make_unique<ActionWatcher>(dispatcher);
  }
}

// The state of every enabled extension's action for one page, as the JSON of `sid_engine_extension_actions`.
std::optional<std::string> BuildSnapshot(content::WebContents* contents) {
  content::BrowserContext* context = contents->GetBrowserContext();
  extensions::ExtensionRegistry* registry = extensions::ExtensionRegistry::Get(context);
  extensions::ExtensionActionManager* manager = extensions::ExtensionActionManager::Get(context);
  if (!registry || !manager) {
    return std::nullopt;
  }
  const int tab_id = extensions::ExtensionTabUtil::GetTabId(contents);
  base::ListValue actions;
  for (const auto& extension : registry->enabled_extensions()) {
    extensions::ExtensionAction* action = manager->GetExtensionAction(*extension);
    if (!action) {
      continue;
    }
    base::DictValue entry;
    entry.Set("id", extension->id());
    entry.Set("name", extension->name());
    entry.Set("type", TypeName(action->action_type()));
    entry.Set("title", action->GetTitle(tab_id));
    entry.Set("badge", action->GetDisplayBadgeText(tab_id));
    // Colours are ARGB integers; as doubles, because a JSON integer here is a signed 32-bit one.
    entry.Set("badge_bg", static_cast<double>(action->GetBadgeBackgroundColor(tab_id)));
    entry.Set("badge_fg", static_cast<double>(action->GetBadgeTextColor(tab_id)));
    entry.Set("visible", action->GetIsVisible(tab_id));
    entry.Set("popup", action->HasPopup(tab_id) ? action->GetPopupUrl(tab_id).spec() : std::string());
    const gfx::Image icon = action->GetExplicitlySetIcon(tab_id);
    if (!icon.IsEmpty()) {
      if (scoped_refptr<base::RefCountedMemory> png = icon.As1xPNGBytes()) {
        entry.Set("icon_png", base::Base64Encode(static_cast<base::span<const uint8_t>>(*png)));
      }
    }
    actions.Append(std::move(entry));
  }
  base::DictValue root;
  root.Set("v", 1);
  root.Set("tab", tab_id);
  root.Set("actions", std::move(actions));
  return base::WriteJson(root);
}

// A popup page of Sid's, and the page it was opened for. Gone when the popup's page is.
class PopupWatch;
using PopupMap = std::map<content::WebContents*, std::unique_ptr<PopupWatch>>;
PopupMap& Popups();

class PopupWatch : public content::WebContentsObserver {
 public:
  PopupWatch(content::WebContents* popup, int owner_browser_id)
      : content::WebContentsObserver(popup), popup_(popup), owner_browser_id_(owner_browser_id) {}
  PopupWatch(const PopupWatch&) = delete;
  PopupWatch& operator=(const PopupWatch&) = delete;

  int owner_browser_id() const { return owner_browser_id_; }

  // content::WebContentsObserver:
  void WebContentsDestroyed() override {
    // This destroys the observer: nothing here may touch it afterwards.
    Popups().erase(popup_);
  }

 private:
  content::WebContents* const popup_;
  const int owner_browser_id_;
};

PopupMap& Popups() {
  static base::NoDestructor<PopupMap> popups;
  return *popups;
}

}  // namespace

extensions::WindowController* PopupOwnerWindowController(content::WebContents* sender) {
  if (!sender) {
    return nullptr;
  }
  const PopupMap& popups = Popups();
  const auto found = popups.find(sender);
  if (found == popups.end()) {
    return nullptr;
  }
  content::WebContents* owner = WebContentsFor(found->second->owner_browser_id());
  if (!owner) {
    return nullptr;
  }
  tabs::TabInterface* tab = tabs::TabInterface::MaybeGetFromContents(owner);
  BrowserWindowInterface* window = tab ? tab->GetBrowserWindowInterface() : nullptr;
  if (!window || window->IsDeleteScheduled()) {
    return nullptr;
  }
  return extensions::BrowserExtensionWindowController::From(window);
}

}  // namespace sid

extern "C" {

SID_ENGINE_EXPORT char* sid_engine_extension_actions(int browser_id) {
  if (!CEF_CURRENTLY_ON_UIT()) {
    return nullptr;
  }
  content::WebContents* contents = sid::WebContentsFor(browser_id);
  if (!contents) {
    return nullptr;
  }
  sid::EnsureWatching(contents->GetBrowserContext());
  const std::optional<std::string> json = sid::BuildSnapshot(contents);
  return json ? sid::CopyOf(*json) : nullptr;
}

SID_ENGINE_EXPORT int sid_engine_extension_action_serial(void) {
  return sid::g_action_serial;
}

SID_ENGINE_EXPORT int sid_engine_extension_action_run(int browser_id, const char* extension_id) {
  if (!CEF_CURRENTLY_ON_UIT() || !extension_id) {
    return SID_ACTION_FAILED;
  }
  content::WebContents* contents = sid::WebContentsFor(browser_id);
  if (!contents) {
    return SID_ACTION_FAILED;
  }
  extensions::ExtensionRegistry* registry = extensions::ExtensionRegistry::Get(contents->GetBrowserContext());
  extensions::ExtensionActionRunner* runner = extensions::ExtensionActionRunner::GetForWebContents(contents);
  const extensions::Extension* extension =
      registry ? registry->enabled_extensions().GetByID(extension_id) : nullptr;
  if (!extension || !runner) {
    return SID_ACTION_FAILED;
  }
  // What Chrome's own button does (ExtensionActionViewController): grant activeTab on the page, run what waited for it, fire
  // action.onClicked when there is no popup, and say what is left for the window to show.
  switch (runner->RunAction(extension, /*grant_tab_permissions=*/true)) {
    case extensions::ExtensionAction::ShowAction::kNone:
      return SID_ACTION_DONE;
    case extensions::ExtensionAction::ShowAction::kShowPopup:
      return SID_ACTION_SHOW_POPUP;
    case extensions::ExtensionAction::ShowAction::kToggleSidePanel:
      return SID_ACTION_TOGGLE_SIDE_PANEL;
  }
  return SID_ACTION_DONE;
}

SID_ENGINE_EXPORT int sid_engine_extension_popup_attach(int popup_browser_id, int owner_browser_id) {
  if (!CEF_CURRENTLY_ON_UIT()) {
    return 0;
  }
  content::WebContents* popup = sid::WebContentsFor(popup_browser_id);
  content::WebContents* owner = sid::WebContentsFor(owner_browser_id);
  if (!popup || !owner || popup == owner) {
    return 0;
  }
  sid::Popups()[popup] = std::make_unique<sid::PopupWatch>(popup, owner_browser_id);
  return 1;
}

SID_ENGINE_EXPORT void sid_engine_extension_popup_detach(int popup_browser_id) {
  if (!CEF_CURRENTLY_ON_UIT()) {
    return;
  }
  if (content::WebContents* popup = sid::WebContentsFor(popup_browser_id)) {
    sid::Popups().erase(popup);
  }
}

SID_ENGINE_EXPORT void sid_engine_free_string(char* text) {
  free(text);
}

}  // extern "C"

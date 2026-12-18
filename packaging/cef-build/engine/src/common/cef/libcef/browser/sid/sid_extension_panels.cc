// Sid's changes to CEF: what an extension asks of a window that Sid draws, and Chrome's own window would give (include/sid_engine.h).
//
// - Side panels. `chrome.sidePanel.open()` and `.close()` reach Chromium's `SidePanelService`, which hands the panel to the side panel of
//   Chrome's window; a page of Sid's has none. patches/common/chromium/extension_side_panel.patch asks Sid first: for a page of CEF's,
//   the request is kept here and Sid opens (or closes) its own panel, beside the page, with the page the extension set for that tab.
// - Keyboard shortcuts. Chrome runs an extension's `chrome.commands` from its window's accelerators; Sid asks here whether the keys
//   pressed on a page are an extension's shortcut, and the command is run as Chrome runs it.
//
// Everything here is called on CEF's UI thread. Nothing here draws.

#define SID_ENGINE_IMPLEMENTATION 1
#include "cef/libcef/browser/sid/sid_engine.h"
#include "cef/libcef/browser/sid/sid_hooks.h"

#include <cstdlib>
#include <cstring>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/json/json_writer.h"
#include "base/memory/scoped_refptr.h"
#include "base/no_destructor.h"
#include "base/values.h"
#include "cef/libcef/browser/browser_host_base.h"
#include "cef/libcef/browser/thread_util.h"
#include "chrome/browser/extensions/api/side_panel/side_panel_service.h"  // and the generated api::side_panel types
#include "chrome/browser/extensions/commands/command_service.h"
#include "chrome/browser/extensions/extension_tab_util.h"
#include "chrome/browser/extensions/window_controller.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/web_contents.h"
#include "extensions/browser/event_router.h"
#include "extensions/browser/extension_event_histogram_value.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/browser/permissions/active_tab_permission_granter.h"
#include "extensions/common/api/extension_action/action_info.h"
#include "extensions/common/command.h"
#include "extensions/common/event_args.h"
#include "extensions/common/extension.h"
#include "extensions/common/manifest_constants.h"
#include "extensions/common/mojom/context_type.mojom.h"
#include "ui/base/accelerators/accelerator.h"
#include "ui/events/event_constants.h"
#include "ui/events/keycodes/keyboard_codes.h"

namespace sid {

namespace {

struct PanelRequest {
  int browser_id;
  std::string extension_id;
  std::string path;
  bool open;
  // "panel" for a side panel's open or close; "activate" for a tab an extension asked to bring to the front.
  const char* kind = "panel";
};

std::vector<PanelRequest>& PanelRequests() {
  static base::NoDestructor<std::vector<PanelRequest>> requests;
  return *requests;
}

int g_panel_serial = 0;

char* CopyOf(const std::string& text) {
  char* copy = static_cast<char*>(malloc(text.size() + 1));
  if (!copy) {
    return nullptr;
  }
  memcpy(copy, text.c_str(), text.size() + 1);
  return copy;
}

// The id of the CEF browser that shows `contents`, or 0 when it is not a page of CEF's (Chromium's own window then keeps the panel).
int BrowserIdOf(content::WebContents* contents) {
  if (!contents) {
    return 0;
  }
  CefRefPtr<CefBrowserHostBase> browser = CefBrowserHostBase::GetBrowserForContents(contents);
  return browser ? browser->GetIdentifier() : 0;
}

content::WebContents* ActiveContentsOf(extensions::WindowController* window) {
  return window ? window->GetActiveTab() : nullptr;
}

bool Keep(content::WebContents* contents, const std::string& extension_id, const std::string& path, bool open) {
  const int browser_id = BrowserIdOf(contents);
  if (!browser_id) {
    return false;
  }
  PanelRequests().push_back({browser_id, extension_id, path, open});
  g_panel_serial++;
  return true;
}

// The page `browser_id` shows, in a regular profile.
content::WebContents* ContentsOf(int browser_id) {
  CefRefPtr<CefBrowserHostBase> browser = CefBrowserHostBase::GetBrowserForBrowserId(browser_id);
  content::WebContents* contents = browser ? browser->GetWebContents() : nullptr;
  if (!contents || !contents->GetBrowserContext() || contents->GetBrowserContext()->IsOffTheRecord()) {
    return nullptr;
  }
  return contents;
}

// The names Chromium gives the command that presses an extension's button, for each kind of button.
bool IsActionCommand(const std::string& name) {
  return name == extensions::manifest_values::kActionCommandEvent ||
         name == extensions::manifest_values::kBrowserActionCommandEvent ||
         name == extensions::manifest_values::kPageActionCommandEvent;
}

// As `ExtensionKeybindingRegistry::CommandExecuted`: `activeTab` on the page, then `chrome.commands.onCommand` with the command's name
// and the page's tab, as a user gesture (so that the extension may open its side panel or a popup in answer).
void RunNamedCommand(content::WebContents* contents, const extensions::Extension* extension, const std::string& command) {
  content::BrowserContext* context = contents->GetBrowserContext();
  if (auto* granter = extensions::ActiveTabPermissionGranter::FromWebContents(contents)) {
    granter->GrantIfRequested(extension);
  }
  auto args = base::MakeRefCounted<extensions::EventArgs>();
  args->data.Append(command);
  const extensions::ExtensionTabUtil::ScrubTabBehavior scrub = extensions::ExtensionTabUtil::GetScrubTabBehavior(
      extension, extensions::mojom::ContextType::kPrivilegedExtension, contents);
  args->data.Append(extensions::ExtensionTabUtil::CreateTabObject(contents, scrub, extension).ToValue());
  auto event = std::make_unique<extensions::Event>(extensions::events::COMMANDS_ON_COMMAND, "commands.onCommand", std::move(args),
                                                   context);
  event->user_gesture = extensions::EventRouter::UserGestureState::kEnabled;
  extensions::EventRouter::Get(context)->DispatchEventToExtension(extension->id(), std::move(event));
}

}  // namespace

void RequestSidTabActivation(content::WebContents* contents) {
  const int browser_id = BrowserIdOf(contents);
  if (!browser_id) {
    return;
  }
  PanelRequests().push_back({browser_id, std::string(), std::string(), /*open=*/false, "activate"});
  g_panel_serial++;
}

bool OpenExtensionSidePanel(content::WebContents* contents, const std::string& extension_id, const std::string& path) {
  return Keep(contents, extension_id, path, /*open=*/true);
}

bool OpenExtensionSidePanelForWindow(extensions::WindowController* window, const std::string& extension_id, const std::string& path) {
  return Keep(ActiveContentsOf(window), extension_id, path, /*open=*/true);
}

bool CloseExtensionSidePanel(content::WebContents* contents, const std::string& extension_id) {
  return Keep(contents, extension_id, std::string(), /*open=*/false);
}

bool CloseExtensionSidePanelForWindow(extensions::WindowController* window, const std::string& extension_id) {
  return Keep(ActiveContentsOf(window), extension_id, std::string(), /*open=*/false);
}

}  // namespace sid

extern "C" SID_ENGINE_EXPORT char* sid_engine_extension_side_panel_requests(void) {
  if (!CEF_CURRENTLY_ON_UIT()) {
    return nullptr;
  }
  base::ListValue list;
  for (const sid::PanelRequest& request : sid::PanelRequests()) {
    base::DictValue item;
    item.Set("browser", request.browser_id);
    item.Set("extension", request.extension_id);
    item.Set("path", request.path);
    item.Set("open", request.open);
    item.Set("kind", request.kind);
    list.Append(std::move(item));
  }
  sid::PanelRequests().clear();
  const std::optional<std::string> json = base::WriteJson(list);
  return json ? sid::CopyOf(*json) : nullptr;
}

extern "C" SID_ENGINE_EXPORT int sid_engine_extension_side_panel_serial(void) {
  return sid::g_panel_serial;
}

extern "C" SID_ENGINE_EXPORT char* sid_engine_extension_side_panel_path(int browser_id, const char* extension_id) {
  if (!CEF_CURRENTLY_ON_UIT() || !extension_id) {
    return nullptr;
  }
  content::WebContents* contents = sid::ContentsOf(browser_id);
  if (!contents) {
    return nullptr;
  }
  content::BrowserContext* context = contents->GetBrowserContext();
  extensions::ExtensionRegistry* registry = extensions::ExtensionRegistry::Get(context);
  const extensions::Extension* extension = registry ? registry->enabled_extensions().GetByID(extension_id) : nullptr;
  extensions::SidePanelService* service = extensions::SidePanelService::Get(context);
  if (!extension || !service) {
    return nullptr;
  }
  const int tab_id = extensions::ExtensionTabUtil::GetTabId(contents);
  extensions::api::side_panel::PanelOptions options = service->GetOptions(*extension, tab_id);
  if (!options.path || options.path->empty() || !options.enabled.value_or(false)) {
    return nullptr;
  }
  return sid::CopyOf(*options.path);
}

extern "C" SID_ENGINE_EXPORT char* sid_engine_extension_key(int browser_id, int key_code, int shift, int control, int alt, int command) {
  if (!CEF_CURRENTLY_ON_UIT()) {
    return nullptr;
  }
  content::WebContents* contents = sid::ContentsOf(browser_id);
  if (!contents) {
    return nullptr;
  }
  int flags = ui::EF_NONE;
  flags |= shift ? ui::EF_SHIFT_DOWN : 0;
  flags |= control ? ui::EF_CONTROL_DOWN : 0;
  flags |= alt ? ui::EF_ALT_DOWN : 0;
  flags |= command ? ui::EF_COMMAND_DOWN : 0;
  // An extension's shortcut always has a modifier (or is a media key, which pages do not see).
  if (flags == ui::EF_NONE || flags == ui::EF_SHIFT_DOWN) {
    return nullptr;
  }
  const ui::Accelerator pressed(static_cast<ui::KeyboardCode>(key_code), flags);
  content::BrowserContext* context = contents->GetBrowserContext();
  extensions::ExtensionRegistry* registry = extensions::ExtensionRegistry::Get(context);
  extensions::CommandService* service = extensions::CommandService::Get(context);
  if (!registry || !service) {
    return nullptr;
  }
  for (const scoped_refptr<const extensions::Extension>& extension : registry->enabled_extensions()) {
    std::string found;
    ui::CommandMap named;
    service->GetNamedCommands(extension->id(), extensions::CommandService::ACTIVE, extensions::CommandService::ANY_SCOPE, &named);
    for (const auto& [name, command_entry] : named) {
      if (command_entry.accelerator() == pressed) {
        found = name;
        break;
      }
    }
    if (found.empty()) {
      for (extensions::ActionInfo::Type type :
           {extensions::ActionInfo::Type::kAction, extensions::ActionInfo::Type::kBrowser, extensions::ActionInfo::Type::kPage}) {
        extensions::Command action;
        bool active = false;
        if (service->GetExtensionActionCommand(extension->id(), type, extensions::CommandService::ACTIVE, &action, &active) &&
            active && action.accelerator() == pressed) {
          found = action.command_name();
          break;
        }
      }
    }
    if (found.empty()) {
      continue;
    }
    // Pressing the button is Sid's to do (its popup and panel are Sid's own); any other command runs here.
    if (!sid::IsActionCommand(found)) {
      sid::RunNamedCommand(contents, extension.get(), found);
    }
    base::DictValue answer;
    answer.Set("extension", extension->id());
    answer.Set("command", found);
    answer.Set("action", sid::IsActionCommand(found));
    const std::optional<std::string> json = base::WriteJson(answer);
    return json ? sid::CopyOf(*json) : nullptr;
  }
  return nullptr;
}

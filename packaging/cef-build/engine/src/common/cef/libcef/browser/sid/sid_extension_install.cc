// Sid's changes to CEF: installing an extension from the Chrome Web Store the way Chrome Sync does (include/sid_engine.h). Sid syncs a
// profile's extensions through its own end-to-end encrypted sync, not Chrome Sync, and brings the extensions of Chrome on the same
// computer; this hands one to Chromium's pending installs as `ExtensionSyncService::ApplySyncData` does for an extension another
// device has, and Chromium's extension updater fetches it from the Store and installs it without a prompt.
//
// Everything here is called on CEF's UI thread. Nothing here draws.

#define SID_ENGINE_IMPLEMENTATION 1
#include "cef/libcef/browser/sid/sid_engine.h"

#include <string>

#include "base/version.h"
#include "cef/libcef/browser/browser_host_base.h"
#include "cef/libcef/browser/thread_util.h"
#include "chrome/browser/extensions/extension_service.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/web_contents.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/browser/extension_system.h"
#include "extensions/browser/pending_extension_manager.h"
#include "extensions/common/extension.h"
#include "extensions/common/extension_urls.h"

namespace sid {

namespace {

// Chrome Sync's predicate for what the Store sends (`ShouldAllowInstall` in extension_sync_service.cc) without its account checks,
// which are Chrome Sync's own: an extension, not a theme or an app.
bool IsSyncableExtension(const extensions::Extension* extension, content::BrowserContext* context) {
  return extension->is_extension() && !extension->is_theme();
}

// An extension id of Chrome's kind: 32 letters from a to p (`crx_file::id_util::IdIsValid`, without a dependency on it).
bool IsExtensionId(const std::string& id) {
  if (id.size() != 32) {
    return false;
  }
  for (char letter : id) {
    if (letter < 'a' || letter > 'p') {
      return false;
    }
  }
  return true;
}

}  // namespace

}  // namespace sid

extern "C" SID_ENGINE_EXPORT int sid_engine_extension_install(int browser_id, const char* extension_id, const char* version) {
  if (!CEF_CURRENTLY_ON_UIT() || !extension_id) {
    return SID_INSTALL_FAILED;
  }
  const std::string id(extension_id);
  if (!sid::IsExtensionId(id)) {
    return SID_INSTALL_FAILED;
  }
  CefRefPtr<CefBrowserHostBase> browser = CefBrowserHostBase::GetBrowserForBrowserId(browser_id);
  content::WebContents* contents = browser ? browser->GetWebContents() : nullptr;
  if (!contents) {
    return SID_INSTALL_FAILED;
  }
  content::BrowserContext* context = contents->GetBrowserContext();
  // A private window's profile keeps no extensions of its own.
  if (!context || context->IsOffTheRecord()) {
    return SID_INSTALL_FAILED;
  }
  extensions::ExtensionRegistry* registry = extensions::ExtensionRegistry::Get(context);
  if (registry && registry->GetInstalledExtension(id)) {
    return SID_INSTALL_INSTALLED;
  }
  extensions::PendingExtensionManager* pending = extensions::PendingExtensionManager::Get(context);
  extensions::ExtensionSystem* system = extensions::ExtensionSystem::Get(context);
  if (!pending || !system || !system->extension_service()) {
    return SID_INSTALL_FAILED;
  }
  // As Chrome Sync does: the extension gets its permissions at install only when the Store gives the version asked for; with an
  // empty or another version Chromium installs it and keeps it off until the person allows them (chrome://extensions).
  const base::Version expected(version ? std::string(version) : std::string());
  // False when the extension is already pending another way (a policy install): it comes all the same.
  pending->AddFromSync(id, extension_urls::GetWebstoreUpdateUrl(), expected, &sid::IsSyncableExtension, /*remote_install=*/false);
  system->extension_service()->CheckForUpdatesSoon();
  return SID_INSTALL_STARTED;
}

// Sid's changes to CEF: an extension's `chrome.storage` as Chrome Sync reaches it (include/sid_engine.h). Chrome Sync carries every
// extension's `chrome.storage.sync` to the account's other devices (its EXTENSION_SETTINGS data type); Sid syncs a profile through
// its own end-to-end encrypted sync, and brings the extensions of Chrome on the same computer with their data. So Sid reads an
// extension's storage area, writes items into it as `chrome.storage.<area>.set` and `.remove` do (the extension's `onChanged`
// fires), and learns which extensions changed their sync area (patches/common/chromium/extension_storage_changes.patch).
//
// Everything here is called on CEF's UI thread, and every `done` is called on it. Nothing here draws.

#define SID_ENGINE_IMPLEMENTATION 1
#include "cef/libcef/browser/sid/sid_engine.h"
#include "cef/libcef/browser/sid/sid_hooks.h"

#include <cstdlib>
#include <cstring>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/memory/scoped_refptr.h"
#include "base/no_destructor.h"
#include "base/values.h"
#include "cef/libcef/browser/browser_host_base.h"
#include "cef/libcef/browser/thread_util.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/web_contents.h"
#include "extensions/browser/api/storage/storage_area_namespace.h"
#include "extensions/browser/api/storage/storage_frontend.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/common/extension.h"

namespace sid {

namespace {

// The extensions whose sync area changed since Sid last asked, per profile. The profile is only compared, never followed: a profile
// that went away leaves an entry nobody asks for.
std::map<const content::BrowserContext*, std::set<std::string>>& ChangedSyncAreas() {
  static base::NoDestructor<std::map<const content::BrowserContext*, std::set<std::string>>> changed;
  return *changed;
}

int g_storage_serial = 0;

// The area Sid names: "sync" or "local". The others (managed, session) are not Sid's to read or write.
std::optional<extensions::StorageAreaNamespace> AreaNamed(const char* area) {
  if (!area) {
    return std::nullopt;
  }
  const std::string name(area);
  if (name == "sync") {
    return extensions::StorageAreaNamespace::kSync;
  }
  if (name == "local") {
    return extensions::StorageAreaNamespace::kLocal;
  }
  return std::nullopt;
}

// The regular profile of the page `browser_id` shows, or null (no such page, or a private window: its profile keeps no extensions).
content::BrowserContext* ProfileOf(int browser_id) {
  CefRefPtr<CefBrowserHostBase> browser = CefBrowserHostBase::GetBrowserForBrowserId(browser_id);
  content::WebContents* contents = browser ? browser->GetWebContents() : nullptr;
  content::BrowserContext* context = contents ? contents->GetBrowserContext() : nullptr;
  if (!context || context->IsOffTheRecord()) {
    return nullptr;
  }
  return context;
}

scoped_refptr<const extensions::Extension> InstalledExtension(content::BrowserContext* context, const char* extension_id) {
  if (!extension_id) {
    return nullptr;
  }
  extensions::ExtensionRegistry* registry = extensions::ExtensionRegistry::Get(context);
  const extensions::Extension* extension = registry ? registry->GetInstalledExtension(extension_id) : nullptr;
  return scoped_refptr<const extensions::Extension>(extension);
}

char* CopyOf(const std::string& text) {
  char* copy = static_cast<char*>(malloc(text.size() + 1));
  if (!copy) {
    return nullptr;
  }
  memcpy(copy, text.c_str(), text.size() + 1);
  return copy;
}

void Finish(sid_engine_storage_done done, void* context, const char* json) {
  if (done) {
    done(context, json);
  }
}

// After the items were set: removes `keys` (when there are any), then says the write is over.
// `frontend` is alive here: the frontend runs this itself, from a callback it binds to its own weak pointer.
void RemoveThenFinish(extensions::StorageFrontend* frontend,
                      scoped_refptr<const extensions::Extension> extension,
                      extensions::StorageAreaNamespace area,
                      std::vector<std::string> keys,
                      sid_engine_storage_done done,
                      void* context,
                      extensions::StorageFrontend::ResultStatus set_status) {
  if (!set_status.success) {
    Finish(done, context, nullptr);
    return;
  }
  if (keys.empty()) {
    Finish(done, context, "{}");
    return;
  }
  frontend->Remove(extension, area, keys,
                   base::BindOnce(
                       [](sid_engine_storage_done done, void* context, extensions::StorageFrontend::ResultStatus status) {
                         Finish(done, context, status.success ? "{}" : nullptr);
                       },
                       done, context));
}

}  // namespace

void OnExtensionStorageChanged(content::BrowserContext* context, const std::string& extension_id, bool sync_area) {
  if (!sync_area || !context) {
    return;
  }
  ChangedSyncAreas()[context].insert(extension_id);
  g_storage_serial++;
}

}  // namespace sid

extern "C" SID_ENGINE_EXPORT int sid_engine_extension_storage_read(int browser_id,
                                                                   const char* extension_id,
                                                                   const char* area,
                                                                   sid_engine_storage_done done,
                                                                   void* context) {
  if (!CEF_CURRENTLY_ON_UIT() || !done) {
    return SID_STORAGE_FAILED;
  }
  const std::optional<extensions::StorageAreaNamespace> storage_area = sid::AreaNamed(area);
  content::BrowserContext* profile = sid::ProfileOf(browser_id);
  if (!storage_area || !profile) {
    return SID_STORAGE_FAILED;
  }
  scoped_refptr<const extensions::Extension> extension = sid::InstalledExtension(profile, extension_id);
  extensions::StorageFrontend* frontend = extensions::StorageFrontend::Get(profile);
  if (!extension || !frontend) {
    return SID_STORAGE_FAILED;
  }
  frontend->GetValues(extension, *storage_area, /*keys=*/std::nullopt,
                      base::BindOnce(
                          [](sid_engine_storage_done done, void* context, extensions::StorageFrontend::GetResult result) {
                            if (!result.status.success || !result.data) {
                              sid::Finish(done, context, nullptr);
                              return;
                            }
                            const std::optional<std::string> json = base::WriteJson(*result.data);
                            sid::Finish(done, context, json ? json->c_str() : nullptr);
                          },
                          done, context));
  return SID_STORAGE_STARTED;
}

extern "C" SID_ENGINE_EXPORT int sid_engine_extension_storage_write(int browser_id,
                                                                    const char* extension_id,
                                                                    const char* area,
                                                                    const char* set_json,
                                                                    const char* remove_json,
                                                                    sid_engine_storage_done done,
                                                                    void* context) {
  if (!CEF_CURRENTLY_ON_UIT()) {
    return SID_STORAGE_FAILED;
  }
  const std::optional<extensions::StorageAreaNamespace> storage_area = sid::AreaNamed(area);
  content::BrowserContext* profile = sid::ProfileOf(browser_id);
  if (!storage_area || !profile) {
    return SID_STORAGE_FAILED;
  }
  scoped_refptr<const extensions::Extension> extension = sid::InstalledExtension(profile, extension_id);
  extensions::StorageFrontend* frontend = extensions::StorageFrontend::Get(profile);
  if (!extension || !frontend) {
    return SID_STORAGE_FAILED;
  }
  base::DictValue items;
  if (set_json && *set_json) {
    std::optional<base::DictValue> parsed = base::JSONReader::ReadDict(set_json, base::JSON_PARSE_RFC);
    if (!parsed) {
      return SID_STORAGE_FAILED;
    }
    items = std::move(*parsed);
  }
  std::vector<std::string> keys;
  if (remove_json && *remove_json) {
    std::optional<base::ListValue> parsed = base::JSONReader::ReadList(remove_json, base::JSON_PARSE_RFC);
    if (!parsed) {
      return SID_STORAGE_FAILED;
    }
    for (const base::Value& key : *parsed) {
      if (!key.is_string()) {
        return SID_STORAGE_FAILED;
      }
      keys.push_back(key.GetString());
    }
  }
  auto after_set = base::BindOnce(&sid::RemoveThenFinish, base::Unretained(frontend), extension, *storage_area, std::move(keys), done,
                                  context);
  if (items.empty()) {
    std::move(after_set).Run(extensions::StorageFrontend::ResultStatus());
  } else {
    frontend->Set(extension, *storage_area, std::move(items), std::move(after_set));
  }
  return SID_STORAGE_STARTED;
}

extern "C" SID_ENGINE_EXPORT char* sid_engine_extension_storage_changes(int browser_id) {
  if (!CEF_CURRENTLY_ON_UIT()) {
    return nullptr;
  }
  content::BrowserContext* profile = sid::ProfileOf(browser_id);
  if (!profile) {
    return nullptr;
  }
  auto& changed = sid::ChangedSyncAreas();
  auto found = changed.find(profile);
  base::ListValue ids;
  if (found != changed.end()) {
    for (const std::string& id : found->second) {
      ids.Append(id);
    }
    changed.erase(found);
  }
  const std::optional<std::string> json = base::WriteJson(ids);
  return json ? sid::CopyOf(*json) : nullptr;
}

extern "C" SID_ENGINE_EXPORT int sid_engine_extension_storage_serial(void) {
  return sid::g_storage_serial;
}

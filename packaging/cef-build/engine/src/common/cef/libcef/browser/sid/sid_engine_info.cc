// Sid's changes to CEF: the marker that says "this is Sid's engine" (include/sid_engine.h). Sid reads it at run time to know that the
// patches of this build are there, and shows "needs Sid's engine" on stock CEF, which has no such function.

#define SID_ENGINE_IMPLEMENTATION 1
#include "cef/libcef/browser/sid/sid_engine.h"

#include "include/cef_version.h"

#define SID_ENGINE_STRINGIFY_(x) #x
#define SID_ENGINE_STRINGIFY(x) SID_ENGINE_STRINGIFY_(x)

extern "C" SID_ENGINE_EXPORT const char* sid_engine_info(void) {
  // "fingerprint": the Blink hooks and the browser-process switch of patches/*/chromium and patches/common/cef/browser_client;
  // "extension-actions": sid_extension_actions.cc and patches/common/chromium/extension_current_window; "extension-install":
  // sid_extension_install.cc; "extension-storage": sid_extension_storage.cc and patches/common/chromium/extension_storage_changes;
  // "extension-panels": sid_extension_panels.cc and patches/common/chromium/extension_side_panel; "extension-windows":
  // sid_extension_windows.cc and patches/common/chromium/extension_windows. One build carries them all: the build script applies
  // Sid's patches as a set.
  static const char kInfo[] = "{\"revision\":" SID_ENGINE_STRINGIFY(SID_ENGINE_REVISION) ",\"cef\":\"" CEF_VERSION
                              "\",\"features\":[\"fingerprint\",\"extension-actions\",\"extension-install\",\"extension-storage\",\"extension-panels\",\"extension-windows\"]}";
  return kInfo;
}

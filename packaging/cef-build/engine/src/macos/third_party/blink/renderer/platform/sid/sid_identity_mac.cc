// Sid's changes to Chromium, on the Mac: the fonts a protected profile's pages may use
// (docs/engine-patches.md).

#include "third_party/blink/renderer/platform/sid/sid_identity_mac.h"

#include <CoreFoundation/CoreFoundation.h>

#include "base/apple/foundation_util.h"
#include "base/apple/scoped_cftyperef.h"
#include "third_party/blink/renderer/platform/sid/sid_identity.h"

namespace blink::sid {

bool FontAllowed(CTFontRef font) {
  const Identity* identity = GetIdentity();
  if (!font || !identity || !identity->fonts) {
    return true;
  }
  base::apple::ScopedCFTypeRef<CFTypeRef> attribute(
      CTFontCopyAttribute(font, kCTFontURLAttribute));
  CFURLRef url = base::apple::CFCast<CFURLRef>(attribute.get());
  if (!url) {
    // Where it lives is not known: kept, rather than break the page.
    return true;
  }
  base::apple::ScopedCFTypeRef<CFStringRef> path(
      CFURLCopyFileSystemPath(url, kCFURLPOSIXPathStyle));
  if (!path) {
    return true;
  }
  // macOS's own fonts, those it comes with and those it downloads when a page needs them, are in
  // /System/Library. One more comes with macOS in /Library/Fonts. Everything else there, and in
  // ~/Library/Fonts, the person or an app installed.
  return CFStringHasPrefix(path.get(), CFSTR("/System/Library/")) ||
         CFStringCompare(path.get(), CFSTR("/Library/Fonts/Arial Unicode.ttf"), 0) ==
             kCFCompareEqualTo;
}

}  // namespace blink::sid

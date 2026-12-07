// Sid's changes to Chromium, on the Mac: the fonts a protected profile's pages may use
// (docs/engine-patches.md).

#ifndef THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_MAC_H_
#define THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_MAC_H_

#include <CoreText/CoreText.h>

#include "third_party/blink/renderer/platform/platform_export.h"

namespace blink::sid {

// Whether a page of this profile may use `font`, found by its name (CSS, canvas, `local()`). With
// the setting `fonts` on (Strong), a page sees only the fonts macOS brings, which every Mac has,
// never the fonts the person installed, which tell one Mac from another. Otherwise it sees them all.
PLATFORM_EXPORT bool FontAllowed(CTFontRef font);

}  // namespace blink::sid

#endif  // THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_MAC_H_

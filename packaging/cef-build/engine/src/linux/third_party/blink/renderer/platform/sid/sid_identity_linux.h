// Sid's changes to Chromium, on Linux: the fonts a protected profile's pages may use
// (docs/engine-patches.md).

#ifndef THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_LINUX_H_
#define THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_LINUX_H_

#include "third_party/blink/renderer/platform/platform_export.h"

class SkTypeface;

namespace blink::sid {

// Whether a page of this profile may use `typeface`, found by its family's name (CSS, canvas,
// `local()`). With the setting `fonts` on (Strong), a page sees only the families an Ubuntu desktop brings (DejaVu, Liberation,
// Noto, Ubuntu's own), which every such PC has, never the fonts the person installed, which tell
// one PC from another. Otherwise it sees them all.
PLATFORM_EXPORT bool TypefaceAllowed(SkTypeface* typeface);

}  // namespace blink::sid

#endif  // THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_LINUX_H_

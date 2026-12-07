// Sid's changes to Chromium, on Linux: the fonts a protected profile's pages may use
// (docs/engine-patches.md).

#include "third_party/blink/renderer/platform/sid/sid_identity_linux.h"

#include <algorithm>
#include <string>
#include <string_view>

#include "base/strings/string_util.h"
#include "third_party/blink/renderer/platform/sid/sid_identity.h"
#include "third_party/skia/include/core/SkString.h"
#include "third_party/skia/include/core/SkTypeface.h"

namespace blink::sid {

namespace {

// The families of the fonts an Ubuntu desktop brings (fonts-dejavu-core, fonts-liberation and
// fonts-ubuntu), in lower case and in order, and every family of Noto's, by its name's beginning
// (`kNotoPrefix`): Ubuntu brings dozens of them, one for each script.
constexpr std::string_view kFamilies[] = {
    "dejavu sans", "dejavu sans condensed", "dejavu sans mono", "dejavu serif",
    "dejavu serif condensed", "liberation mono", "liberation sans", "liberation sans narrow",
    "liberation serif", "ubuntu", "ubuntu condensed", "ubuntu mono", "ubuntu sans",
    "ubuntu sans mono",
};

constexpr std::string_view kNotoPrefix = "noto ";

}  // namespace

bool TypefaceAllowed(SkTypeface* typeface) {
  const Identity* identity = GetIdentity();
  if (!typeface || !identity || !identity->fonts) {
    return true;
  }
  SkString family;
  typeface->getFamilyName(&family);
  const std::string name =
      base::ToLowerASCII(std::string_view(family.c_str(), family.size()));
  return name.starts_with(kNotoPrefix) ||
         std::ranges::binary_search(kFamilies, std::string_view(name));
}

}  // namespace blink::sid

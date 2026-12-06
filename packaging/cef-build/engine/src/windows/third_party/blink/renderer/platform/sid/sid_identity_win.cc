// Sid's changes to Chromium, on Windows: the fonts a protected profile's pages may use
// (docs/engine-patches.md).

#include "third_party/blink/renderer/platform/sid/sid_identity_win.h"

#include <algorithm>
#include <string>
#include <string_view>

#include "base/strings/string_util.h"
#include "third_party/blink/renderer/platform/sid/sid_identity.h"
#include "third_party/skia/include/core/SkString.h"
#include "third_party/skia/include/core/SkTypeface.h"

namespace blink::sid {

namespace {

// The families Windows 11 brings in every language (Microsoft's list of Windows 11's fonts), in
// lower case and in order. A language's own fonts, which Windows adds with the language, are not
// here: a page that asks for them gets the fallback a PC without them gets.
constexpr std::string_view kFamilies[] = {
    "arial", "arial black", "bahnschrift", "bahnschrift condensed", "bahnschrift light",
    "bahnschrift semibold", "bahnschrift semilight", "calibri", "calibri light", "cambria",
    "cambria math", "candara", "candara light", "cascadia code", "cascadia mono", "comic sans ms",
    "consolas", "constantia", "corbel", "corbel light", "courier new", "ebrima",
    "franklin gothic medium", "gabriola", "gadugi", "georgia", "hololens mdl2 assets", "impact",
    "ink free", "javanese text", "leelawadee ui", "leelawadee ui semilight", "lucida console",
    "lucida sans unicode", "malgun gothic", "malgun gothic semilight", "marlett",
    "microsoft himalaya", "microsoft jhenghei", "microsoft jhenghei light", "microsoft jhenghei ui",
    "microsoft jhenghei ui light", "microsoft new tai lue", "microsoft phagspa",
    "microsoft sans serif", "microsoft tai le", "microsoft yahei", "microsoft yahei light",
    "microsoft yahei ui", "microsoft yahei ui light", "microsoft yi baiti", "mingliu-extb",
    "mingliu_hkscs-extb", "mongolian baiti", "ms gothic", "ms pgothic", "ms ui gothic", "mv boli",
    "myanmar text", "nirmala text", "nirmala ui", "nirmala ui semilight", "nsimsun",
    "palatino linotype", "pmingliu-extb", "segoe fluent icons", "segoe mdl2 assets", "segoe print",
    "segoe script", "segoe ui", "segoe ui black", "segoe ui emoji", "segoe ui historic",
    "segoe ui light", "segoe ui semibold", "segoe ui semilight", "segoe ui symbol",
    "segoe ui variable", "segoe ui variable display", "segoe ui variable small",
    "segoe ui variable text", "simsun", "simsun-extb", "simsun-extg", "sitka banner",
    "sitka display", "sitka heading", "sitka small", "sitka subheading", "sitka text", "sylfaen",
    "symbol", "tahoma", "times new roman", "trebuchet ms", "verdana", "webdings", "wingdings",
    "yu gothic", "yu gothic light", "yu gothic medium", "yu gothic ui", "yu gothic ui light",
    "yu gothic ui semibold", "yu gothic ui semilight",
};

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
  return std::ranges::binary_search(kFamilies, std::string_view(name));
}

}  // namespace blink::sid

// Sid's changes to Chromium: a protected profile's fingerprint settings, in its renderers
// (docs/engine-patches.md). The hooks in Chromium's own files (patches/*/chromium) are a line or
// two each; what they do is here.
//
// The browser process puts the settings on the command line of every renderer it starts for a
// protected profile (`--sid-identity`, from the profile's `sid.identity` preference, which Sid
// sets; patches/common/cef/browser_client.patch). Chromium never puts two profiles in one renderer,
// so a page, its frames and its dedicated, shared and service workers all read the same settings,
// from their first instruction. A renderer of a profile that is not protected has none, and every
// function below hands back what it was given.
//
// The word "identity" is the reference browser's, where the same patches made a profile pass for
// another computer. Sid's levels (Standard, Strong) only add noise to what a page can measure and
// make a few values uniform: they do not disguise the computer, and they are not Tor Browser.

#ifndef THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_H_
#define THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_H_

#include <stddef.h>
#include <stdint.h>

#include <string>

#include "base/containers/span.h"
#include "third_party/blink/renderer/platform/platform_export.h"
#include "third_party/blink/renderer/platform/wtf/text/wtf_string.h"
#include "third_party/skia/include/core/SkRefCnt.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

class SkImage;
class SkPixmap;

namespace blink {

class AudioChannel;

namespace sid {

// The settings, as Sid made them (`engine_identity` in crates/browser-core/src/preferences/fingerprint.rs).
struct Identity {
  // Made once for the profile, kept for its life: the same profile gives the same noise on every
  // visit, two profiles give different noise. Never shared between profiles.
  uint64_t seed = 0;
  // 1 Standard, 2 Strong (informational: every switch below is its own field).
  int level = 0;
  // An IANA time zone; empty keeps the Mac's.
  std::string time_zone;
  // The screen, in points; zero keeps the real one.
  int screen_width = 0;
  int screen_height = 0;
  // `navigator.hardwareConcurrency`; zero keeps the real count.
  int cores = 0;
  // The chip in the GPU's name: this Mac's ("Apple M2 Pro") and the identity's ("Apple M2 Max"),
  // of the same generation. Empty keeps the real name.
  std::string gpu_from;
  std::string gpu_to;
  // Noise of the seed in what canvas and WebGL hand back, and in audio.
  bool canvas_noise = false;
  bool audio_noise = false;
  // Pages find only the fonts the operating system itself brings (the per-system hooks).
  bool fonts = false;
  // `speechSynthesis.getVoices()` lists Google Chrome's voices after the system's.
  bool voices = false;
  // The screen is reported as the largest common size (1280x720 ... 3840x2160) that fits in the
  // real one, so that many computers share a value; never larger than the real screen.
  bool screen_bucket = false;
};

// The settings of this renderer's profile, or null when it is not protected.
PLATFORM_EXPORT const Identity* GetIdentity();

// The identity's time zone becomes ICU's default, the first time this is called (before any
// script, from `TimeZoneController::Init`). True when the time zone is the identity's: the Mac's own
// changes are then ignored.
PLATFORM_EXPORT bool FixTimeZone();

// `navigator.hardwareConcurrency`, in pages and workers.
PLATFORM_EXPORT unsigned Cores(unsigned real);

// The screen. `rect` is the real screen's rectangle (`screen`) or its available part: the
// identity's has the same insets (the menu bar, the Dock), so `availWidth` and `availHeight` agree
// with it.
PLATFORM_EXPORT gfx::Rect ScreenRect(const gfx::Rect& rect, const gfx::Rect& screen);
PLATFORM_EXPORT gfx::Size ScreenSize(const gfx::Size& real);

// WebGL's unmasked renderer, with the identity's chip.
PLATFORM_EXPORT String GpuRenderer(const String& real);

// Canvas read-back. The noise touches one in eight of the anti-aliased edge pixels, by one step in
// one colour, where real devices differ; what is on screen is never touched. A pixel's noise
// depends on where it is in the canvas (`origin_x`, `origin_y`: where the read begins), so that
// every read of it agrees. 8-bit RGBA and BGRA only; other formats are left as they are.
//
// The pixels of `getImageData`, in place.
PLATFORM_EXPORT void NoisePixmap(const SkPixmap& pixmap, int origin_x, int origin_y);
// The pixels `readPixels` wrote (RGBA, rows of `width` pixels), in place.
PLATFORM_EXPORT void NoiseRgba(base::span<uint8_t> pixels,
                               int width,
                               int height,
                               int origin_x,
                               int origin_y);
// An image about to be encoded (`toBlob`, `convertToBlob`): a copy with the noise, or the image as
// it is.
PLATFORM_EXPORT sk_sp<SkImage> NoisyImage(sk_sp<SkImage> image);
// The same for `toDataURL`'s buffer: `image` and `pixmap` become the copy's.
PLATFORM_EXPORT void NoiseExport(sk_sp<SkImage>& image, SkPixmap& pixmap);

// Audio read-back: noise of a ten-millionth (inaudible) on one in sixteen of the samples an
// `OfflineAudioContext` renders, `frames` of `channel` from `first_frame` on. Silence stays silent.
PLATFORM_EXPORT void NoiseAudio(AudioChannel* channel,
                                size_t frames,
                                size_t first_frame,
                                unsigned channel_index);
// `AnalyserNode.getFloatFrequencyData`, in decibels.
PLATFORM_EXPORT void NoiseFrequencyData(base::span<float> data);

// The voices Google Chrome adds to the system's (`speechSynthesis.getVoices()`): none unless the
// profile's settings ask for them.
struct Voice {
  const char* name;
  const char* lang;
};
PLATFORM_EXPORT base::span<const Voice> ChromeVoices();

}  // namespace sid
}  // namespace blink

#endif  // THIRD_PARTY_BLINK_RENDERER_PLATFORM_SID_SID_IDENTITY_H_

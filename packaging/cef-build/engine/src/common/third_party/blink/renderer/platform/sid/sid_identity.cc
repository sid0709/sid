// Sid's changes to Chromium: a protected profile's fingerprint settings, in its renderers
// (docs/engine-patches.md). sid_identity.h says what each function is for.

#include "third_party/blink/renderer/platform/sid/sid_identity.h"

#include <algorithm>
#include <memory>
#include <optional>
#include <utility>

#include "base/base64.h"
#include "base/command_line.h"
#include "base/json/json_reader.h"
#include "base/no_destructor.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "base/values.h"
#include "third_party/blink/renderer/platform/audio/audio_channel.h"
#include "third_party/icu/source/common/unicode/unistr.h"
#include "third_party/icu/source/i18n/unicode/timezone.h"
#include "third_party/skia/include/core/SkData.h"
#include "third_party/skia/include/core/SkImage.h"
#include "third_party/skia/include/core/SkPixmap.h"
#include "ui/gfx/skia_span_util.h"

namespace blink::sid {

namespace {

// What the browser process gives a protected profile's renderers: the settings as JSON, in base64
// (patches/common/cef/browser_client.patch).
constexpr char kIdentitySwitch[] = "sid-identity";

// A read of more pixels than this (4096 by 4096) is left as it is.
constexpr int64_t kMaxNoisePixels = int64_t{4096} * 4096;

std::optional<Identity> ReadIdentity() {
  const base::CommandLine& command_line = *base::CommandLine::ForCurrentProcess();
  if (!command_line.HasSwitch(kIdentitySwitch)) {
    return std::nullopt;
  }
  std::string json;
  if (!base::Base64Decode(command_line.GetSwitchValueASCII(kIdentitySwitch), &json)) {
    return std::nullopt;
  }
  std::optional<base::DictValue> dict = base::JSONReader::ReadDict(json, base::JSON_PARSE_RFC);
  if (!dict) {
    return std::nullopt;
  }
  Identity identity;
  const std::string* seed = dict->FindString("seed");
  if (!seed || !base::HexStringToUInt64(*seed, &identity.seed)) {
    return std::nullopt;
  }
  if (const std::string* zone = dict->FindString("timezone"); zone && base::IsStringASCII(*zone)) {
    identity.time_zone = *zone;
  }
  const int width = dict->FindInt("screen_width").value_or(0);
  const int height = dict->FindInt("screen_height").value_or(0);
  if (width >= 320 && width <= 16384 && height >= 240 && height <= 16384) {
    identity.screen_width = width;
    identity.screen_height = height;
  }
  if (const int cores = dict->FindInt("cores").value_or(0); cores >= 1 && cores <= 256) {
    identity.cores = cores;
  }
  const std::string* gpu_from = dict->FindString("gpu_from");
  const std::string* gpu_to = dict->FindString("gpu_to");
  if (gpu_from && gpu_to && !gpu_from->empty() && !gpu_to->empty()) {
    identity.gpu_from = *gpu_from;
    identity.gpu_to = *gpu_to;
  }
  identity.canvas_noise = dict->FindBool("canvas").value_or(false);
  identity.audio_noise = dict->FindBool("audio").value_or(false);
  identity.level = dict->FindInt("level").value_or(0);
  identity.fonts = dict->FindBool("fonts").value_or(false);
  identity.voices = dict->FindBool("voices").value_or(false);
  identity.screen_bucket = dict->FindBool("screen_bucket").value_or(false);
  return identity;
}

// The largest of the common screen sizes (in CSS pixels) that fits in `real` in both directions;
// `real` itself when none does. Never larger than the real screen, so a page never learns of room
// the window cannot have.
gfx::Size BucketSize(const gfx::Size& real) {
  static constexpr gfx::Size kBuckets[] = {
      gfx::Size(1280, 720),  gfx::Size(1366, 768),  gfx::Size(1440, 900),
      gfx::Size(1536, 864),  gfx::Size(1600, 900),  gfx::Size(1680, 1050),
      gfx::Size(1920, 1080), gfx::Size(2560, 1440), gfx::Size(3840, 2160),
  };
  gfx::Size best = real;
  int64_t best_area = 0;
  for (const gfx::Size& bucket : kBuckets) {
    const int64_t area = int64_t{bucket.width()} * bucket.height();
    if (bucket.width() <= real.width() && bucket.height() <= real.height() && area > best_area) {
      best = bucket;
      best_area = area;
    }
  }
  return best;
}

// The size the settings give the screen, or false to keep the real one.
bool TargetScreen(const Identity& identity, const gfx::Size& real, gfx::Size* target) {
  if (identity.screen_width > 0) {
    *target = gfx::Size(identity.screen_width, identity.screen_height);
    return true;
  }
  if (identity.screen_bucket) {
    *target = BucketSize(real);
    return true;
  }
  return false;
}

bool ApplyTimeZone() {
  const Identity* identity = GetIdentity();
  if (!identity || identity->time_zone.empty()) {
    return false;
  }
  std::unique_ptr<icu::TimeZone> zone(icu::TimeZone::createTimeZone(
      icu::UnicodeString(identity->time_zone.c_str(), -1, US_INV)));
  if (!zone || *zone == icu::TimeZone::getUnknown()) {
    return false;
  }
  icu::TimeZone::adoptDefault(zone.release());
  return true;
}

// The seed's noise for a place, as stage B's `hash` (app/Sources/App/IdentityScript.swift).
uint32_t Mix(uint32_t value) {
  value ^= value >> 16;
  value *= 0x85ebca6bu;
  value ^= value >> 13;
  value *= 0xc2b2ae35u;
  value ^= value >> 16;
  return value;
}

uint32_t Hash(const Identity& identity, uint32_t x, uint32_t y, uint32_t salt) {
  const uint32_t low = static_cast<uint32_t>(identity.seed);
  const uint32_t high = static_cast<uint32_t>(identity.seed >> 32);
  return Mix(low ^ Mix((x * 73856093u) ^ (y * 19349663u) ^ (salt * 83492791u) ^ high));
}

bool SamePixel(base::span<const uint8_t> pixels, size_t a, size_t b) {
  return pixels[a] == pixels[b] && pixels[a + 1] == pixels[b + 1] &&
         pixels[a + 2] == pixels[b + 2] && pixels[a + 3] == pixels[b + 3];
}

// One in eight of the anti-aliased edge pixels (those unlike the pixel to their right or below),
// one colour by one step. Flat areas and transparent pixels are untouched. A pixel is compared with
// pixels not yet changed (those after it), so the noise does not spread.
void NoisePixels(const Identity& identity,
                 base::span<uint8_t> pixels,
                 int width,
                 int height,
                 size_t row_bytes,
                 int origin_x,
                 int origin_y,
                 bool bgra,
                 bool premultiplied) {
  if (width <= 0 || height <= 0 || int64_t{width} * height > kMaxNoisePixels) {
    return;
  }
  const size_t row = static_cast<size_t>(width) * 4;
  if (row_bytes < row ||
      pixels.size() < row_bytes * static_cast<size_t>(height - 1) + row) {
    return;
  }
  for (int y = 0; y < height; ++y) {
    for (int x = 0; x < width; ++x) {
      const size_t at = static_cast<size_t>(y) * row_bytes + static_cast<size_t>(x) * 4;
      const uint8_t alpha = pixels[at + 3];
      if (alpha == 0) {
        continue;
      }
      const bool edge = (x + 1 < width && !SamePixel(pixels, at, at + 4)) ||
                        (y + 1 < height && !SamePixel(pixels, at, at + row_bytes));
      if (!edge) {
        continue;
      }
      // In unsigned arithmetic: a read far from the origin wraps instead of overflowing.
      const uint32_t hash =
          Hash(identity, static_cast<uint32_t>(origin_x) + static_cast<uint32_t>(x),
               static_cast<uint32_t>(origin_y) + static_cast<uint32_t>(y), 1);
      if (hash & 7) {
        continue;
      }
      // Red, green or blue, wherever the format keeps it.
      const size_t colour = (hash >> 3) % 3;
      const size_t channel = at + (bgra ? 2 - colour : colour);
      // A premultiplied colour is never above its alpha.
      const int high = premultiplied ? alpha : 255;
      const int value = pixels[channel];
      const int noisy =
          value >= high ? value - 1 : value == 0 ? 1 : value + ((hash & 256) ? 1 : -1);
      pixels[channel] = static_cast<uint8_t>(noisy);
    }
  }
}

}  // namespace

const Identity* GetIdentity() {
  static const base::NoDestructor<std::optional<Identity>> identity(ReadIdentity());
  return identity->has_value() ? &identity->value() : nullptr;
}

bool FixTimeZone() {
  static const bool fixed = ApplyTimeZone();
  return fixed;
}

unsigned Cores(unsigned real) {
  const Identity* identity = GetIdentity();
  return identity && identity->cores > 0 ? static_cast<unsigned>(identity->cores) : real;
}

gfx::Rect ScreenRect(const gfx::Rect& rect, const gfx::Rect& screen) {
  const Identity* identity = GetIdentity();
  gfx::Size target;
  if (!identity || !TargetScreen(*identity, screen.size(), &target)) {
    return rect;
  }
  const int inset_width = std::max(0, screen.width() - rect.width());
  const int inset_height = std::max(0, screen.height() - rect.height());
  return gfx::Rect(rect.x(), rect.y(), std::max(0, target.width() - inset_width),
                   std::max(0, target.height() - inset_height));
}

gfx::Size ScreenSize(const gfx::Size& real) {
  const Identity* identity = GetIdentity();
  gfx::Size target;
  if (!identity || !TargetScreen(*identity, real, &target)) {
    return real;
  }
  return target;
}

String GpuRenderer(const String& real) {
  const Identity* identity = GetIdentity();
  if (!identity || identity->gpu_from.empty()) {
    return real;
  }
  // "ANGLE (Apple, ANGLE Metal Renderer: Apple M2 Pro, Unspecified Version)": the chip is followed
  // by a comma, so "Apple M2" does not take "Apple M2 Pro" for itself.
  String renderer = real;
  renderer.Replace(String::FromUtf8(identity->gpu_from + ","),
                   String::FromUtf8(identity->gpu_to + ","));
  return renderer;
}

void NoisePixmap(const SkPixmap& pixmap, int origin_x, int origin_y) {
  const Identity* identity = GetIdentity();
  if (!identity || !identity->canvas_noise || !pixmap.addr()) {
    return;
  }
  const SkColorType type = pixmap.colorType();
  if (type != kRGBA_8888_SkColorType && type != kBGRA_8888_SkColorType) {
    return;
  }
  NoisePixels(*identity, gfx::SkPixmapToWritableSpan(pixmap), pixmap.width(), pixmap.height(),
              pixmap.rowBytes(), origin_x, origin_y, type == kBGRA_8888_SkColorType,
              pixmap.alphaType() == kPremul_SkAlphaType);
}

void NoiseRgba(base::span<uint8_t> pixels, int width, int height, int origin_x, int origin_y) {
  const Identity* identity = GetIdentity();
  if (!identity || !identity->canvas_noise || width <= 0) {
    return;
  }
  NoisePixels(*identity, pixels, width, height, static_cast<size_t>(width) * 4, origin_x, origin_y,
              /*bgra=*/false, /*premultiplied=*/false);
}

sk_sp<SkImage> NoisyImage(sk_sp<SkImage> image) {
  SkPixmap pixmap;
  if (!image || !image->peekPixels(&pixmap)) {
    return image;
  }
  NoiseExport(image, pixmap);
  return image;
}

void NoiseExport(sk_sp<SkImage>& image, SkPixmap& pixmap) {
  const Identity* identity = GetIdentity();
  if (!identity || !identity->canvas_noise || !pixmap.addr()) {
    return;
  }
  const SkColorType type = pixmap.colorType();
  if (type != kRGBA_8888_SkColorType && type != kBGRA_8888_SkColorType) {
    return;
  }
  // The pixels may be the canvas's own: the noise goes into a copy.
  sk_sp<SkData> data = gfx::MakeSkDataFromSpanWithCopy(gfx::SkPixmapToSpan(pixmap));
  if (!data) {
    return;
  }
  NoisePixmap(SkPixmap(pixmap.info(), data->writable_data(), pixmap.rowBytes()), 0, 0);
  sk_sp<SkImage> noisy =
      SkImages::RasterFromData(pixmap.info(), std::move(data), pixmap.rowBytes());
  if (!noisy || !noisy->peekPixels(&pixmap)) {
    return;
  }
  image = std::move(noisy);
}

void NoiseAudio(AudioChannel* channel, size_t frames, size_t first_frame, unsigned channel_index) {
  const Identity* identity = GetIdentity();
  if (!identity || !identity->audio_noise || !channel || channel->IsSilent()) {
    return;
  }
  base::span<float> samples = channel->MutableSpan();
  samples = samples.first(std::min(frames, samples.size()));
  for (size_t i = 0; i < samples.size(); ++i) {
    if (samples[i] == 0.0f) {
      continue;
    }
    const uint32_t hash =
        Hash(*identity, static_cast<uint32_t>(first_frame + i), channel_index, 3);
    if ((hash & 15) == 0) {
      samples[i] += (hash & 16 ? 1.0f : -1.0f) * 1e-7f;
    }
  }
}

void NoiseFrequencyData(base::span<float> data) {
  const Identity* identity = GetIdentity();
  if (!identity || !identity->audio_noise) {
    return;
  }
  for (size_t i = 0; i < data.size(); ++i) {
    const uint32_t hash = Hash(*identity, static_cast<uint32_t>(i), 7, 4);
    if ((hash & 15) == 0) {
      data[i] += (hash & 16 ? 1.0f : -1.0f) * 1e-4f;
    }
  }
}

base::span<const Voice> ChromeVoices() {
  // Google Chrome's own, from its speech extension, after the system's, as Chrome lists them.
  static constexpr Voice kVoices[] = {
      {"Google Deutsch", "de-DE"},
      {"Google US English", "en-US"},
      {"Google UK English Female", "en-GB"},
      {"Google UK English Male", "en-GB"},
      {"Google español", "es-ES"},
      {"Google español de Estados Unidos", "es-US"},
      {"Google français", "fr-FR"},
      {"Google हिन्दी", "hi-IN"},
      {"Google Bahasa Indonesia", "id-ID"},
      {"Google italiano", "it-IT"},
      {"Google 日本語", "ja-JP"},
      {"Google 한국의", "ko-KR"},
      {"Google Nederlands", "nl-NL"},
      {"Google polski", "pl-PL"},
      {"Google português do Brasil", "pt-BR"},
      {"Google русский", "ru-RU"},
      {"Google 普通话（中国大陆）", "zh-CN"},
      {"Google 粤語（香港）", "zh-HK"},
      {"Google 國語（臺灣）", "zh-TW"},
  };
  const Identity* identity = GetIdentity();
  if (!identity || !identity->voices) {
    return {};
  }
  return kVoices;
}

}  // namespace blink::sid

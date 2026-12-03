# Can GPUI and Chromium share one window?

**Short answer:** a GPUI window can be the browser chrome. Putting Chromium in that same window, with GPUI drawn on top of the page, without copying every frame through the CPU, is not supported by the GPUI version this project compiles (0.2.2).

This page separates three kinds of statements:

- **Verified here** — read in the `gpui 0.2.2` crate this binary links, or measured by `cargo run --release -- --bench` on this Mac.
- **Verified upstream, not in 0.2.2** — read on Zed's `main` branch or in an open pull request, and absent from the crate we compiled.
- **Not measured** — named so it is not mistaken for a result.

## What was built

The window is a normal GPUI window:

- a tab strip
- back, forward, and reload
- an editable address bar with clipboard and IME
- a suggestion list painted after the page, so it sits above the image
- live resize
- a status line with the last frame's pixel size and copy time

The page is a BGRA buffer filled on the CPU and handed to `RenderImage` / `Window::paint_image`. GPUI stores that buffer in its sprite atlas. Each new frame uses a new image id, and the previous image is removed with `Window::drop_image`, because the atlas keeps the first upload for a given id and ignores later byte changes. That behavior is in `Window::paint_image` in gpui 0.2.2: the atlas key is `image_id` plus frame index.

A second path parents a plain `NSView` to the view pointer from `raw_window_handle::HasWindowHandle`. `Window::window_handle()` is a different method and returns GPUI's `AnyWindowHandle`. The raw AppKit pointer is the trait method. The strip is not a browser engine. It exists to show stacking.

## Integration paths

```mermaid
flowchart TB
  subgraph chrome [GPUI window]
    tabs[Tab strip and address bar]
    page[Content rectangle]
    overlay[Suggestion list]
  end
  tabs --> page
  page --> overlay

  subgraph pathA [Path A — native child]
    cefWin[CEF windowed browser]
    ns[NSView or HWND]
    cefWin --> ns --> page
  end

  subgraph pathB [Path B — shared texture]
    osr[CEF off-screen BGRA]
    share[IOSurface, DXGI handle, or DMA-BUF]
    osr --> share --> page
  end

  subgraph pathC [Path C — what 0.2.2 can do]
    cpu[CPU BGRA buffer]
    atlas[GPUI sprite atlas]
    cpu --> atlas --> page
  end
```

### Path A — native child window

**In gpui 0.2.2 (verified in the crate):** there is no `platform_view` and no `NativeView`. The public window does implement `raw_window_handle::HasWindowHandle`. On macOS that pointer is GPUI's layer-backed `NSView` (`platform/mac/window.rs` stores `native_view` and returns it as an `AppKitWindowHandle`). A child view added there is an AppKit subview of the view that owns the Metal layer. AppKit draws subviews above that layer. GPUI 0.2.2 does not cut a hole in the layer, so GPUI pixels cannot cover the child. A suggestion list painted by GPUI lands under the strip.

**On later Zed main (not in the crate we compiled):** pull request 67311, merged 22 November 2026, adds `NativeView`. The view sits behind the Metal layer, the renderer erases the scene inside the view's bounds, and GPUI elements painted afterward cover the view. The pull request states that other platforms get a no-op and `NativeView::new` fails everywhere except macOS. That is the API a production macOS embed would use. It is not in 0.2.2.

Windows GPUI 0.2.2 has an `HWND` inside the platform window. Nothing in the public 0.2.2 API hosts an arbitrary child `HWND` the way `NativeView` hosts an `NSView`. Linux GPUI has no equivalent.

CEF's windowed mode can parent its browser view to an `NSView` or `HWND` and keep Chromium's GPU process and sandbox. That combination was not linked or run here. The obstacle on 0.2.2 is GPUI's compositing, which the blue strip is there to show.

### Path B — shared GPU texture

**In gpui 0.2.2 (verified in the crate):** `surface()` accepts a `CVPixelBuffer` on macOS only (`src/elements/surface.rs`). `metal_renderer.rs` `draw_surfaces` contains:

```rust
assert_eq!(
    surface.image_buffer.get_pixel_format(),
    kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
);
```

That format is bi-planar NV12, the format Zed uses for screen sharing. A BGRA buffer, which is what CEF accelerated paint produces, fails the assert and aborts the process. The same NV12 check is in the Blade renderer, and on non-macOS that renderer skips surfaces. The Windows DirectX renderer `draw_surfaces` returns success without drawing when the list is non-empty.

`Window::gpu_specs` is hard-coded to `None` on macOS in this crate. The bench report records `gpu_specs_from_gpui: null`.

**Upstream, not shipped in 0.2.2:** pull request 61291 proposes teaching `draw_surfaces` to sample a single-plane BGRA `CVPixelBuffer`. It was still open on 13 November 2026. This project did not re-check that pull request on 2 December 2026, and the published 0.2.2 crate does not contain the change. Until it lands, passing a CEF IOSurface through `CVPixelBufferCreateWithIOSurface` into `surface()` is a crash, not a zero-copy path.

The `cef` crate from Tauri can import a shared texture into a **wgpu** device (IOSurface, D3D11, or DMA-BUF). GPUI's macOS renderer is Metal through its own device, not that wgpu device. An import into a second device does not show up in the GPUI window. Bridging the two devices is another copy unless both sides share the same IOSurface and GPUI can sample it, which is the BGRA `surface()` gap above.

### Path C — CPU image, measured here

This is the path the prototype runs. It is appropriate for a still image. It is a poor fit for a live page, because every animation frame allocates a new atlas entry and uploads the whole buffer.

## Measured run

One release run, 2 December 2026, Apple M1 Pro, built-in Liquid Retina XDR plus a 5K panel reported by `system_profiler` after the timer stopped. Command: `cargo run --release -- --bench`. Full JSON: [bench-results.json](bench-results.json).

The timer invalidated the view every 8 ms and changed the scroll offset every tick, so the atlas could not reuse a frame. The run lasted 4.00 seconds of wall time after the first paint, including two programmatic resizes (780×560, then 1280×860 points). Frames wider than 1920 device pixels or taller than 1200 were scaled down before the copy. The widest uploaded frame was 1920×1057, so the cap was active.

| Figure | Value | How it was obtained |
| --- | --- | --- |
| Frames | 342 | Intervals between paints |
| Average interval | 11.7 ms (about 85 fps) | 4.00 s / 342 frames |
| Median interval | 9.17 ms (about 109 fps) | Sorted paint intervals |
| 95th percentile | 19.6 ms (about 51 fps) | Sorted paint intervals |
| Slowest frame | 139 ms | Max interval |
| Pixel-fill time, median | 0.43 ms | Clock around the CPU fill only |
| Pixel-fill time, 95th percentile | 0.99 ms | Same clock |
| Process CPU | 1.59 s, 39.8% of one core | `getrusage` over the 4.00 s |
| Derived CPU per frame | 4.7 ms | 1.59 s / 342 frames |
| Bytes handed to `RenderImage` | 2393 MiB | Sum of buffer sizes, not a GPU counter |
| Resident memory | 97 MB, then 121–125 MB | `ps -o rss` about every 20 frames |
| GPU utilization | not measured | `Window::gpu_specs` returns `None` |
| VRAM | not measured | No counter in this process |
| Chromium | not in the process | CEF was not linked |

A 60 Hz frame budget is 16.7 ms. A 120 Hz budget is 8.3 ms. The median frame beat the 60 Hz budget and missed the 120 Hz budget. One frame in twenty missed the 60 Hz budget. The pixel fill is a small part of the frame. Most of the 4.7 ms of process CPU per frame is GPUI, the atlas upload, and window-system work, and this run did not split those apart.

Resize did not collapse the median. The narrow phase median was 9.05 ms and the wide phase median was 9.06 ms. The narrow phase had the worst tail: 95th percentile 23.8 ms.

### What this run does not say

- It does not say how fast Chromium would paint. There is no CEF-only baseline, because CEF was not linked.
- It does not say how many milliseconds the GPU spent copying a texture. The 2393 MiB figure is how many bytes the CPU built.
- It does not say whether a person would feel the scrolling. No click-to-photon probe was attached.
- It does not include the display's refresh rate as an input. The intervals above are what the process achieved.
- Third-party notes, including measurements published with `gpui-cef`, are not results of this run.

## Platform matrix

| Question | macOS, gpui 0.2.2 | Windows, gpui 0.2.2 | Linux, gpui 0.2.2 |
| --- | --- | --- | --- |
| GPUI window, tabs, text field, IME API | Yes. This binary ran. | API is in the same crate. Not run here. | Same. Not run here. |
| Public child-view element | No | No | No |
| Raw native window handle | Yes, `NSView` | The platform window has an `HWND`. Not wrapped for embedders. | Wayland and X11 handles exist inside the platform module. |
| GPUI drawn above a child view | No hole in the Metal layer | No host API | No host API |
| `NativeView` with a hole, GPUI on top | On Zed main after 22 Nov 2026, not in 0.2.2 | No-op on that main branch | No-op on that main branch |
| Zero-copy `surface()` | NV12 only. Other formats abort. | Function returns without drawing | Skipped in the Blade renderer |
| BGRA `surface()` | Proposed in open PR 61291. Not in 0.2.2. | No surface draw | No surface draw |
| CPU BGRA via `RenderImage` | Measured on this Mac | Code path exists. Not measured. | Code path exists. Not measured. |
| `Window::gpu_specs` | Always `None` | Documented as `None` on the method | Not checked in this run |

## Recommendation

Use GPUI for the chrome. Do not ship a Chromium page through the sprite atlas.

For a production embed, the realistic order is:

1. Move the macOS embed onto Zed's `NativeView` (the hole-punch path), and parent a windowed CEF browser to that view. That keeps Chromium's compositor, sandbox, and input, and lets GPUI dialogs cover the page. It does not exist on Windows or Linux in the code reviewed here, so those platforms need a GPUI change of the same kind before they can match it.
2. Treat shared-texture off-screen rendering as blocked on GPUI until `surface()` accepts BGRA on macOS and an equivalent import exists for DirectX and Vulkan. Importing CEF's texture into wgpu does not display it in GPUI.
3. Keep the CPU atlas path for snapshots and tests. The measured cost, about 7 MiB of new pixels on a typical frame and a 95th percentile past 16.7 ms, is the wrong budget for a page that animates at 60 or 120 Hz.

Linking CEF is still required before anyone can claim a browser. This prototype stops at the GPUI boundary on purpose: that boundary is what decides whether the rest of the work is worth doing.

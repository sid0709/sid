# Can GPUI and Chromium share one window?

**Short answer:** a GPUI window can be the browser chrome. Putting Chromium in that same window, with GPUI drawn on top of the page, without copying every frame through the CPU, is not supported by the GPUI version this project compiles (0.2.2).

This page separates three kinds of statements:

- **Verified here** — read in the `gpui 0.2.2` crate this project links.
- **Verified upstream, not in 0.2.2** — read on Zed's `main` branch or in an open pull request, and absent from the crate we compiled.
- **Not measured** — named so it is not mistaken for a result.

## What was built

A synthetic paint example, `render_probe`, used to live in the desktop crate. It has been removed. It drew a fake page on the CPU and was not a browser benchmark. The notes below describe that prototype and the GPUI 0.2.2 APIs it was checked against.

The window was a normal GPUI window:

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

`Window::gpu_specs` is hard-coded to `None` on macOS in this crate.

**Upstream, not shipped in 0.2.2:** pull request 61291 proposes teaching `draw_surfaces` to sample a single-plane BGRA `CVPixelBuffer`. It was still open on 13 November 2026. This project did not re-check that pull request on 2 December 2026, and the published 0.2.2 crate does not contain the change. Until it lands, passing a CEF IOSurface through `CVPixelBufferCreateWithIOSurface` into `surface()` is a crash, not a zero-copy path.

The `cef` crate from Tauri can import a shared texture into a **wgpu** device (IOSurface, D3D11, or DMA-BUF). GPUI's macOS renderer is Metal through its own device, not that wgpu device. An import into a second device does not show up in the GPUI window. Bridging the two devices is another copy unless both sides share the same IOSurface and GPUI can sample it, which is the BGRA `surface()` gap above.

### Path C — CPU image

This is the path the removed prototype used. It is appropriate for a still image. It is a poor fit for a live page, because every animation frame allocates a new atlas entry and uploads the whole buffer.

The prototype's frame-timing log was removed with it. That log timed a CPU-filled fake page. It did not run Chromium, and it did not record a BrowserBench score or the display refresh rate.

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
| CPU BGRA via `RenderImage` | The removed probe used this path | Code path exists. Not measured. | Code path exists. Not measured. |
| `Window::gpu_specs` | Always `None` | Documented as `None` on the method | Not checked in this run |

## Recommendation

Use GPUI for the chrome. Do not ship a Chromium page through the sprite atlas.

For a production embed, the realistic order is:

1. Move the macOS embed onto Zed's `NativeView` (the hole-punch path), and parent a windowed CEF browser to that view. That keeps Chromium's compositor, sandbox, and input, and lets GPUI dialogs cover the page. It does not exist on Windows or Linux in the code reviewed here, so those platforms need a GPUI change of the same kind before they can match it.
2. Treat shared-texture off-screen rendering as blocked on GPUI until `surface()` accepts BGRA on macOS and an equivalent import exists for DirectX and Vulkan. Importing CEF's texture into wgpu does not display it in GPUI.
3. Keep the CPU atlas path for snapshots. It is the wrong budget for a page that animates at the display refresh rate.

Linking CEF is still required before anyone can claim a browser. The removed prototype stopped at the GPUI boundary on purpose: that boundary is what decides whether the rest of the work is worth doing.

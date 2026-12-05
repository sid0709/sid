mod input;
mod paint;

use std::io;

use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use raw_window_handle::{RawWindowHandle, WindowHandle};

use crate::host::Viewport;

pub use input::{InputModifiers, PointerButton, PointerState};
pub use paint::{PaintFrame, PaintFrames};
pub(crate) use paint::{RenderState, handler};

pub(crate) struct PageHost {
    bounds: Viewport,
    parent: cef::sys::cef_window_handle_t,
    render: RenderState,
}

impl PageHost {
    pub(crate) fn new(parent: WindowHandle<'_>, bounds: Viewport) -> io::Result<Self> {
        let parent = match parent.as_raw() {
            RawWindowHandle::Xlib(handle) => handle.window as _,
            RawWindowHandle::Xcb(handle) => handle.window.get() as _,
            RawWindowHandle::Wayland(_) => 0,
            _ => return Err(io::Error::other("CEF needs an X11 or Wayland window")),
        };
        Ok(Self {
            bounds,
            parent,
            render: RenderState::new(bounds),
        })
    }

    /// Popups are kept as pages on macOS only so far: here there is never one to take in.
    pub(crate) fn adopt(
        _parent: WindowHandle<'_>,
        _bounds: Viewport,
        _host: &BrowserHost,
    ) -> io::Result<Self> {
        Err(io::Error::other("Popups are kept as pages on macOS only"))
    }

    pub(crate) fn render_state(&self) -> RenderState {
        self.render.clone()
    }

    pub(crate) fn reparent(
        &mut self,
        _host: &BrowserHost,
        parent: WindowHandle<'_>,
    ) -> io::Result<()> {
        self.parent = match parent.as_raw() {
            RawWindowHandle::Xlib(handle) => handle.window as _,
            RawWindowHandle::Xcb(handle) => handle.window.get() as _,
            RawWindowHandle::Wayland(_) => 0,
            _ => return Err(io::Error::other("CEF needs an X11 or Wayland window")),
        };
        Ok(())
    }

    pub(crate) fn window_info(&self) -> WindowInfo {
        WindowInfo::default().set_as_windowless(self.parent)
    }

    pub(crate) fn set_visible(&self, host: &BrowserHost, visible: bool) {
        host.was_hidden(i32::from(!visible));
        if visible {
            host.invalidate(cef::PaintElementType::VIEW);
        }
    }

    pub(crate) fn resize(&mut self, host: &BrowserHost, viewport: Viewport) {
        if self.bounds != viewport {
            let scale_changed = self.bounds.scale != viewport.scale;
            self.bounds = viewport;
            self.render.set_viewport(viewport);
            if scale_changed {
                host.notify_screen_info_changed();
            }
            host.was_resized();
        }
    }
}

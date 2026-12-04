use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use cocoa::{
    base::id,
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{msg_send, sel, sel_impl};

use super::PageHost;

impl PageHost {
    pub(crate) fn inspector_window(&self) -> WindowInfo {
        let x = self.page_width();
        let rect = cef::Rect {
            x,
            y: 0,
            width: (self.viewport.width - x).max(1),
            height: self.viewport.height.max(1),
        };
        let mut info = WindowInfo::default().set_as_child(self.container.cast(), &rect);
        info.runtime_style = cef::RuntimeStyle::ALLOY;
        info
    }

    pub(crate) fn inspector_docked(&self) -> bool {
        self.inspector_docked
    }

    pub(crate) fn layout_children(
        &mut self,
        page: &BrowserHost,
        inspector: Option<&BrowserHost>,
        resized: bool,
    ) {
        let docked = inspector.is_some();
        if !resized && self.inspector_docked == docked {
            return;
        }
        self.inspector_docked = docked;
        let width = self.viewport.width.max(1);
        let left = inspector.map_or(width, |_| self.page_width());
        let height = self.viewport.height.max(1);
        set_child_frame(page, 0, left, height);
        if let Some(inspector) = inspector {
            set_child_frame(inspector, left, (width - left).max(1), height);
        }
    }

    fn page_width(&self) -> i32 {
        let width = self.viewport.width.max(2);
        let minimum = (width / 2).min(250);
        let panel = (width * 2 / 5).max(minimum).min(560);
        width - panel
    }
}

fn set_child_frame(host: &BrowserHost, x: i32, width: i32, height: i32) {
    let view: id = host.window_handle().cast();
    if !view.is_null() {
        // SAFETY: CEF owns this child NSView and both browsers run on the AppKit thread.
        unsafe {
            let frame = NSRect::new(
                NSPoint::new(f64::from(x), 0.),
                NSSize::new(f64::from(width), f64::from(height)),
            );
            let _: () = msg_send![view, setFrame: frame];
        }
    }
}

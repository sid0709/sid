#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::{InspectorHost, PageHost};

#[cfg(target_os = "windows")]
pub(crate) mod capture;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::{InspectorHost, PageHost};

#[cfg(target_os = "linux")]
pub(crate) use crate::offscreen::PageHost;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
}

impl Viewport {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn child_rect(self) -> cef::Rect {
        cef::Rect {
            x: 0,
            y: 0,
            width: self.width.max(1),
            height: self.height.max(1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub radius: i32,
}

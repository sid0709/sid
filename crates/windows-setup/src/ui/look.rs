//! What the window draws with at one screen scale: Figtree (carried in the program) and Sid's mark
//! (the program's own icon).

use windows::Win32::Foundation::{HINSTANCE, RECT};
use windows::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DeleteObject, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW,
};
use windows::core::PCWSTR;

use super::wide;

const REGULAR: &[u8] = include_bytes!("../../../design-tokens/fonts/Figtree-Regular.ttf");
const MEDIUM: &[u8] = include_bytes!("../../../design-tokens/fonts/Figtree-Medium.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../../design-tokens/fonts/Figtree-SemiBold.ttf");
const MARK: &[u8] = include_bytes!("../../../../assets/icon/AppIcon-Windows-256.png");

#[derive(Clone, Copy)]
pub(super) enum Face {
    Title,
    Body,
    Label,
    Button,
    Small,
}

pub(super) struct Look {
    pub(super) scale: f32,
    instance: HINSTANCE,
    fonts: [HFONT; 5],
}

/// Fonts from memory and GDI+, once for the program.
fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        for font in [REGULAR, MEDIUM, SEMIBOLD] {
            let count = 0;
            // SAFETY: the bytes are part of the program, so they outlive every use.
            unsafe {
                AddFontMemResourceEx(font.as_ptr().cast(), font.len() as u32, None, &count);
            }
        }
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        // SAFETY: valid in and out parameters. GDI+ runs until the program ends.
        unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
    });
}

impl Look {
    pub(super) fn new(instance: HINSTANCE, scale: f32) -> Self {
        start();
        let font = |family: &str, size: f32, weight: i32| {
            let family = wide(family);
            // SAFETY: the family name is NUL-terminated.
            unsafe {
                CreateFontW(
                    -(size * scale).round() as i32,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    u32::from(DEFAULT_PITCH.0),
                    PCWSTR(family.as_ptr()),
                )
            }
        };
        Self {
            scale,
            instance,
            fonts: [
                font("Figtree SemiBold", 22.0, 600),
                font("Figtree", 13.5, 400),
                font("Figtree Medium", 13.5, 500),
                font("Figtree SemiBold", 14.0, 600),
                font("Figtree", 12.5, 400),
            ],
        }
    }

    /// The same at another scale.
    pub(super) fn at_scale(&self, scale: f32) -> Self {
        Self::new(self.instance, scale)
    }

    /// A length of the design on this screen.
    pub(super) fn px(&self, value: i32) -> i32 {
        (value as f32 * self.scale).round() as i32
    }

    /// A rectangle of the design: left, top, width, height.
    pub(super) fn rect(&self, x: i32, y: i32, width: i32, height: i32) -> RECT {
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + width),
            bottom: self.px(y + height),
        }
    }

    pub(super) fn font(&self, face: Face) -> HFONT {
        self.fonts[face as usize]
    }

    /// Sid's mark at `size`, which the caller destroys: resource 1 is the icon packaging gives the
    /// program; a developer's build, which has none, draws the same picture from the program.
    pub(super) fn mark(&self, size: i32) -> Option<HICON> {
        // SAFETY: a resource id of this program's own instance.
        let given = unsafe {
            LoadImageW(
                Some(self.instance),
                PCWSTR(std::ptr::without_provenance(1)),
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            )
        }
        .ok()
        .map(|handle| HICON(handle.0));
        // SAFETY: a whole PNG, which Windows takes as an icon's image.
        given.or_else(|| unsafe {
            CreateIconFromResourceEx(MARK, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR).ok()
        })
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        for font in self.fonts {
            // SAFETY: a font this made, not selected anywhere now.
            let _ = unsafe { DeleteObject(font.into()) };
        }
    }
}

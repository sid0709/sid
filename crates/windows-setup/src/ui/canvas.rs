//! Sid's colors, smooth shapes (GDI+) and text (GDI) on a device context.

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    DRAW_TEXT_FORMAT, DT_NOPREFIX, DrawTextW, HDC, HFONT, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::Graphics::GdiPlus::{
    FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateFromHDC, GdipCreatePath,
    GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath,
    GdipDeletePen, GdipDrawLine, GdipDrawPath, GdipFillPath, GdipSetSmoothingMode, GpBrush,
    GpGraphics, GpPath, GpPen, GpSolidFill, SmoothingModeAntiAlias, UnitPixel,
};

pub(super) const INK: u32 = 0x15110C;
pub(super) const SECOND: u32 = 0x445564;
pub(super) const THIRD: u32 = 0x6A7785;
pub(super) const BLUE: u32 = 0x3D6CF5;
pub(super) const BLUE_PRESSED: u32 = 0x2F58CC;
pub(super) const WHITE: u32 = 0xFFFFFF;
pub(super) const TRACK: u32 = 0xEEF0F3;
pub(super) const EDGE: u32 = 0xD9D6D0;
pub(super) const HAIRLINE: u32 = 0xDCE3EA;
pub(super) const HOVER: u32 = 0xF3F5F7;
pub(super) const BOX: u32 = 0xA4B0BC;

/// A color of the design as GDI+ takes it, fully opaque.
pub(super) fn opaque(color: u32) -> u32 {
    0xff00_0000 | color
}

/// The same color as GDI takes it (blue first).
fn colorref(color: u32) -> COLORREF {
    COLORREF((color >> 16) | (color & 0xff00) | ((color & 0xff) << 16))
}

/// Draws `words` into `area` as `format` says.
pub(super) fn text(dc: HDC, font: HFONT, color: u32, area: RECT, words: &str, format: DRAW_TEXT_FORMAT) {
    if words.is_empty() {
        return;
    }
    let mut units: Vec<u16> = words.encode_utf16().collect();
    let mut area = area;
    // SAFETY: a live device context and font; the buffer and rectangle outlive the calls.
    unsafe {
        let previous = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, colorref(color));
        DrawTextW(dc, &mut units, &mut area, format | DT_NOPREFIX);
        SelectObject(dc, previous);
    }
}

/// A GDI+ drawing on a device context. Dropped before GDI draws on the same context.
pub(super) struct Canvas(*mut GpGraphics);

impl Canvas {
    pub(super) fn new(dc: HDC) -> Self {
        let mut graphics = std::ptr::null_mut();
        // SAFETY: a live device context and a valid out-parameter.
        unsafe {
            GdipCreateFromHDC(dc, &mut graphics);
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
        }
        Self(graphics)
    }

    fn path(x: f32, y: f32, width: f32, height: f32, radius: f32) -> *mut GpPath {
        let mut path = std::ptr::null_mut();
        let d = (radius * 2.0).min(width).min(height).max(0.1);
        // SAFETY: a new path, built from numbers.
        unsafe {
            GdipCreatePath(FillModeAlternate, &mut path);
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + width - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + width - d, y + height - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + height - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
        }
        path
    }

    /// A rectangle with round corners, filled. `shape` is its left, top, width and height.
    pub(super) fn fill(&self, shape: [f32; 4], radius: f32, argb: u32) {
        let [x, y, width, height] = shape;
        let path = Self::path(x, y, width, height, radius);
        let mut brush: *mut GpSolidFill = std::ptr::null_mut();
        // SAFETY: the graphics, path and brush are live, and freed here.
        unsafe {
            GdipCreateSolidFill(argb, &mut brush);
            GdipFillPath(self.0, brush.cast::<GpBrush>(), path);
            GdipDeleteBrush(brush.cast::<GpBrush>());
            GdipDeletePath(path);
        }
    }

    /// The outline of a rectangle with round corners.
    pub(super) fn stroke(&self, shape: [f32; 4], radius: f32, argb: u32, weight: f32) {
        let [x, y, width, height] = shape;
        let path = Self::path(x, y, width, height, radius);
        let mut pen: *mut GpPen = std::ptr::null_mut();
        // SAFETY: the graphics, path and pen are live, and freed here.
        unsafe {
            GdipCreatePen1(argb, weight, UnitPixel, &mut pen);
            GdipDrawPath(self.0, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }

    pub(super) fn line(&self, from: (f32, f32), to: (f32, f32), argb: u32, weight: f32) {
        let mut pen: *mut GpPen = std::ptr::null_mut();
        // SAFETY: the graphics and pen are live, and the pen is freed here.
        unsafe {
            GdipCreatePen1(argb, weight, UnitPixel, &mut pen);
            GdipDrawLine(self.0, pen, from.0, from.1, to.0, to.1);
            GdipDeletePen(pen);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: the graphics this made.
        unsafe { GdipDeleteGraphics(self.0) };
    }
}

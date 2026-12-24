//! The design of 24 December 2026, drawn: a page's mark, words and bar, and the buttons and check
//! boxes over it.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DT_CENTER, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK, DeleteDC, DeleteObject, HDC, SRCCOPY, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx};

use super::canvas::{
    BLUE, BLUE_PRESSED, BOX, Canvas, EDGE, HAIRLINE, HOVER, INK, SECOND, THIRD, TRACK, WHITE,
    opaque, text,
};
use super::look::{Face, Look};

/// Whether the pointer is over a control, holds it, or the keyboard is on it.
#[derive(Clone, Copy)]
pub(super) struct Press {
    pub(super) hot: bool,
    pub(super) pressed: bool,
    pub(super) focus: bool,
}

pub(super) struct PageView<'a> {
    pub(super) icon: (i32, i32),
    pub(super) title: &'a str,
    pub(super) body: &'a str,
    pub(super) progress: Option<(u32, &'static str)>,
    pub(super) version: bool,
}

/// An area's left, top, width and height.
fn shape(area: RECT) -> [f32; 4] {
    [
        area.left as f32,
        area.top as f32,
        (area.right - area.left) as f32,
        (area.bottom - area.top) as f32,
    ]
}

/// The whole page, drawn off the screen and copied to it at once so that nothing flickers.
pub(super) fn page(look: &Look, dc: HDC, area: RECT, page: Option<PageView<'_>>) {
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    // SAFETY: a memory context and bitmap made for `dc`, selected, copied and freed here.
    unsafe {
        let memory = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        let previous = SelectObject(memory, bitmap.into());
        draw(look, memory, width as f32, height as f32, page);
        let _ = BitBlt(dc, 0, 0, width, height, Some(memory), 0, 0, SRCCOPY);
        SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }
}

fn draw(look: &Look, dc: HDC, width: f32, height: f32, page: Option<PageView<'_>>) {
    let scale = look.scale;
    {
        let canvas = Canvas::new(dc);
        canvas.fill([-1.0, -1.0, width + 2.0, height + 2.0], 0.0, opaque(WHITE));
        canvas.stroke([0.5, 0.5, width - 1.0, height - 1.0], 8.0 * scale, opaque(EDGE), 1.0);
    }
    let Some(page) = page else {
        return;
    };
    let (top, size) = page.icon;
    tile(look, dc, width, look.px(top) as f32, look.px(size) as f32);
    let below = top + size;
    let centered = DT_CENTER | DT_SINGLELINE;
    let title = look.rect(40, below + 20, 440, 30);
    text(dc, look.font(Face::Title), INK, title, page.title, centered);
    let body = look.rect(90, below + 58, 340, 44);
    text(dc, look.font(Face::Body), SECOND, body, page.body, DT_CENTER | DT_WORDBREAK);
    if let Some((percent, step)) = page.progress {
        let canvas = Canvas::new(dc);
        let (long, high) = (look.px(320) as f32, look.px(6) as f32);
        let (left, at) = ((width - long) / 2.0, look.px(below + 108) as f32);
        canvas.fill([left, at, long, high], high / 2.0, opaque(TRACK));
        let done = long * percent as f32 / 100.0;
        if done >= 1.0 {
            canvas.fill([left, at, done.max(high), high], high / 2.0, opaque(BLUE));
        }
        drop(canvas);
        let words = if step.is_empty() {
            format!("{percent}%")
        } else {
            format!("{percent}% · {step}")
        };
        let line = look.rect(90, below + 124, 340, 20);
        text(dc, look.font(Face::Small), THIRD, line, &words, centered);
    }
    if page.version {
        let line = look.rect(90, 366, 340, 20);
        let version = concat!("Sid ", env!("CARGO_PKG_VERSION"));
        text(dc, look.font(Face::Small), THIRD, line, version, centered);
    }
}

/// The white tile with Sid's mark, and its soft shadow.
fn tile(look: &Look, dc: HDC, width: f32, y: f32, side: f32) {
    let scale = look.scale;
    let (x, radius) = ((width - side) / 2.0, side * 0.23);
    {
        let canvas = Canvas::new(dc);
        for (spread, alpha) in [(6.0_f32, 0x05_u32), (4.0, 0x07), (2.0, 0x09)] {
            let spread = spread * scale;
            let shadow = [
                x - spread,
                y - spread + 6.0 * scale,
                side + spread * 2.0,
                side + spread * 2.0,
            ];
            canvas.fill(shadow, radius + spread, (alpha << 24) | INK);
        }
        canvas.fill([x, y, side, side], radius, opaque(WHITE));
        canvas.stroke([x, y, side, side], radius, opaque(HAIRLINE), 1.0);
    }
    let mark = (side * 0.74).round() as i32;
    if let Some(icon) = look.mark(mark) {
        let inset = (side - mark as f32) / 2.0;
        let (left, at) = ((x + inset).round() as i32, (y + inset).round() as i32);
        // SAFETY: a live device context, and an icon destroyed once drawn.
        unsafe {
            let _ = DrawIconEx(dc, left, at, icon, mark, mark, 0, None, DI_NORMAL);
            let _ = DestroyIcon(icon);
        }
    }
}

/// The cross at the top right.
pub(super) fn close(look: &Look, dc: HDC, area: RECT, press: Press) {
    let canvas = Canvas::new(dc);
    let [x, y, width, height] = shape(area);
    let fill = if press.hot || press.pressed { HOVER } else { WHITE };
    canvas.fill([x, y, width, height], 0.0, opaque(fill));
    let (middle, half) = ((x + width / 2.0, y + height / 2.0), 5.0 * look.scale);
    for way in [1.0, -1.0] {
        canvas.line(
            (middle.0 - half, middle.1 - half * way),
            (middle.0 + half, middle.1 + half * way),
            opaque(SECOND),
            look.scale,
        );
    }
}

/// A button with round corners: blue when it is the one to press.
pub(super) fn button(look: &Look, dc: HDC, area: RECT, label: &str, primary: bool, press: Press) {
    {
        let canvas = Canvas::new(dc);
        let [x, y, width, height] = shape(area);
        canvas.fill([x, y, width, height], 0.0, opaque(WHITE));
        let radius = 10.0 * look.scale;
        if primary {
            let color = if press.pressed || press.hot {
                BLUE_PRESSED
            } else {
                BLUE
            };
            canvas.fill([x, y, width, height], radius, opaque(color));
        } else {
            if press.pressed || press.hot {
                canvas.fill([x, y, width, height], radius, opaque(HOVER));
            }
            let edge = [x + 0.5, y + 0.5, width - 1.0, height - 1.0];
            canvas.stroke(edge, radius, opaque(HAIRLINE), 1.0);
        }
        if press.focus {
            let inset = 3.0 * look.scale;
            let ring = if primary { WHITE } else { BLUE };
            let inner = [x + inset, y + inset, width - inset * 2.0, height - inset * 2.0];
            canvas.stroke(inner, radius - inset, opaque(ring), 1.5 * look.scale);
        }
    }
    let color = if primary { WHITE } else { INK };
    let format = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    text(dc, look.font(Face::Button), color, area, label, format);
}

/// A check box with its words, and a note under them.
pub(super) fn check(
    look: &Look,
    dc: HDC,
    area: RECT,
    words: (&str, &str),
    on: bool,
    press: Press,
) {
    let scale = look.scale;
    let [x, y, width, height] = shape(area);
    {
        let canvas = Canvas::new(dc);
        canvas.fill([x, y, width, height], 0.0, opaque(WHITE));
        let (side, top, radius) = (18.0 * scale, y + scale, 5.0 * scale);
        if on {
            canvas.fill([x, top, side, side], radius, opaque(BLUE));
            let at = |dx: f32, dy: f32| (x + dx * scale * 1.5, top + dy * scale * 1.5);
            canvas.line(at(2.5, 6.2), at(4.8, 8.5), opaque(WHITE), 2.4 * scale);
            canvas.line(at(4.8, 8.5), at(9.5, 3.5), opaque(WHITE), 2.4 * scale);
        } else {
            let edge = [x + 0.75, top + 0.75, side - 1.5, side - 1.5];
            canvas.stroke(edge, radius, opaque(BOX), 1.5 * scale);
        }
        if press.focus {
            let ring = [x - 0.5, top - 0.5, side + 1.0, side + 1.0];
            canvas.stroke(ring, 6.0 * scale, opaque(BLUE), 1.5 * scale);
        }
    }
    let line = |top: f32, high: f32| RECT {
        left: (x + 28.0 * scale) as i32,
        top: (y + top * scale) as i32,
        right: area.right,
        bottom: (y + (top + high) * scale) as i32,
    };
    let (label, note) = words;
    let left = DT_LEFT | DT_SINGLELINE;
    text(dc, look.font(Face::Label), INK, line(0.0, 19.0), label, left);
    text(dc, look.font(Face::Small), THIRD, line(20.0, 18.0), note, left);
}

use std::sync::{Arc, Mutex, MutexGuard};

use cef::*;

use crate::{Engine, host::Viewport};

pub struct PaintFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Default)]
pub struct PaintFrames {
    pub page: Option<PaintFrame>,
    pub popup: Option<(Viewport, PaintFrame)>,
    pub popup_closed: bool,
}

struct RenderData {
    view: Viewport,
    popup_bounds: Option<Viewport>,
    frames: PaintFrames,
}

#[derive(Clone)]
pub(crate) struct RenderState(Arc<Mutex<RenderData>>);

impl RenderState {
    pub(crate) fn new(view: Viewport) -> Self {
        Self(Arc::new(Mutex::new(RenderData {
            view,
            popup_bounds: None,
            frames: PaintFrames::default(),
        })))
    }

    fn data(&self) -> MutexGuard<'_, RenderData> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn set_viewport(&self, viewport: Viewport) {
        self.data().view = viewport;
    }
}

impl Engine {
    pub fn take_frames(&self, tab: browser_core::TabId) -> PaintFrames {
        self.visible_page(tab)
            .map_or_else(PaintFrames::default, |page| {
                std::mem::take(&mut page.render_state().data().frames)
            })
    }
}

pub(crate) fn handler(state: RenderState) -> RenderHandler {
    Pixels::new(state)
}

wrap_render_handler! {
    struct Pixels { state: RenderState }
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, output: Option<&mut Rect>) {
            if let Some(output) = output {
                let view = self.state.data().view;
                *output = Rect { x: 0, y: 0, width: view.width.max(1), height: view.height.max(1) };
            }
        }

        fn screen_info(&self, _browser: Option<&mut Browser>, output: Option<&mut ScreenInfo>) -> i32 {
            if let Some(output) = output {
                let view = self.state.data().view;
                output.device_scale_factor = view.scale;
                output.depth = 24;
                output.depth_per_component = 8;
                output.rect = Rect { x: 0, y: 0, width: view.width, height: view.height };
                output.available_rect = output.rect.clone();
                return 1;
            }
            0
        }

        fn on_popup_show(&self, _browser: Option<&mut Browser>, show: i32) {
            if show == 0 {
                let mut data = self.state.data();
                data.popup_bounds = None;
                data.frames.popup = None;
                data.frames.popup_closed = true;
            }
        }

        fn on_popup_size(&self, _browser: Option<&mut Browser>, bounds: Option<&Rect>) {
            if let Some(bounds) = bounds {
                let mut data = self.state.data();
                data.popup_bounds = Some(Viewport {
                    x: bounds.x, y: bounds.y, width: bounds.width, height: bounds.height,
                    scale: data.view.scale,
                });
            }
        }

        fn on_paint(&self, _browser: Option<&mut Browser>, kind: PaintElementType, _dirty: Option<&[Rect]>,
            buffer: *const u8, width: i32, height: i32) {
            if buffer.is_null() || !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
                return;
            }
            let length = width as usize * height as usize * 4;
            // SAFETY: CEF passes width × height BGRA pixels which remain valid until this callback returns.
            let bgra = unsafe { std::slice::from_raw_parts(buffer, length) }.to_vec();
            let frame = PaintFrame { width: width as u32, height: height as u32, bgra };
            let mut data = self.state.data();
            if kind == PaintElementType::VIEW {
                data.frames.page = Some(frame);
            } else if let Some(bounds) = data.popup_bounds {
                data.frames.popup = Some((bounds, frame));
            }
        }
    }
}

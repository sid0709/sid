mod input;

use std::{cell::RefCell, rc::Rc, sync::Arc};

use browser_core::TabId;
use engine_cef::{Engine, PaintFrame, Viewport};
use gpui::{Bounds, ContentMask, Corners, Pixels, RenderImage, Window, point, px, size};

use super::ViewportState;

#[derive(Clone, Default)]
pub(super) struct ViewFrames(Rc<RefCell<Images>>);

#[derive(Default)]
struct Images {
    tab: Option<TabId>,
    page: Option<Arc<RenderImage>>,
    popup: Option<(Viewport, Arc<RenderImage>)>,
}

impl ViewportState {
    pub(crate) fn update_frames(
        &self,
        primary: Option<TabId>,
        secondary: Option<TabId>,
        engine: &Engine,
        window: &mut Window,
    ) -> bool {
        let first = self.frames.update(primary, engine, window);
        let second = self.split_frames.update(secondary, engine, window);
        first || second
    }
}

impl ViewFrames {
    fn update(&self, tab: Option<TabId>, engine: &Engine, window: &mut Window) -> bool {
        let updates = tab.map_or_else(Default::default, |id| engine.take_frames(id));
        let mut images = self.0.borrow_mut();
        let switched = images.tab != tab;
        let changed =
            switched || updates.page.is_some() || updates.popup.is_some() || updates.popup_closed;
        if switched {
            images.tab = tab;
            discard(window, images.page.take());
        }
        if let Some(frame) = updates.page.and_then(render_image) {
            discard(window, images.page.replace(frame));
        }
        if switched || updates.popup_closed {
            discard(window, images.popup.take().map(|(_, frame)| frame));
        }
        if let Some((bounds, frame)) = updates.popup
            && let Some(image) = render_image(frame)
        {
            discard(
                window,
                images
                    .popup
                    .replace((bounds, image))
                    .map(|(_, frame)| frame),
            );
        }
        changed
    }
}

impl ViewFrames {
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let images = self.0.borrow();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(frame) = &images.page {
                let _ = window.paint_image(bounds, Corners::default(), frame.clone(), 0, false);
            }
            if let Some((popup, frame)) = &images.popup {
                let offset = point(px(popup.x as f32), px(popup.y as f32));
                let popup = Bounds::new(
                    bounds.origin + offset,
                    size(px(popup.width as f32), px(popup.height as f32)),
                );
                let _ = window.paint_image(popup, Corners::default(), frame.clone(), 0, false);
            }
        });
    }
}

fn render_image(frame: PaintFrame) -> Option<Arc<RenderImage>> {
    let image = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(image)])))
}

fn discard(window: &mut Window, image: Option<Arc<RenderImage>>) {
    if let Some(image) = image {
        let _ = window.drop_image(image);
    }
}

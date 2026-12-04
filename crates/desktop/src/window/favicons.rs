use std::{collections::HashMap, sync::Arc};

use browser_core::{Tab, TabId};
use gpui::{RenderImage, Window};

#[derive(Default)]
pub(super) struct Favicons(HashMap<TabId, (String, Arc<RenderImage>)>);

impl Favicons {
    pub(super) fn update(
        &mut self,
        tab: TabId,
        address: String,
        png: &[u8],
        window: &mut Window,
    ) -> bool {
        let Ok(image) = image::load_from_memory_with_format(png, image::ImageFormat::Png) else {
            return false;
        };
        let mut frame = image.to_rgba8();
        for pixel in frame.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let image = Arc::new(RenderImage::new([image::Frame::new(frame)]));
        self.remove(tab, window);
        self.0.insert(tab, (address, image));
        true
    }

    pub(super) fn remove(&mut self, id: TabId, window: &mut Window) {
        if let Some((_, image)) = self.0.remove(&id) {
            let _ = window.drop_image(image);
        }
    }

    pub(super) fn get(&self, tab: &Tab) -> Option<Arc<RenderImage>> {
        let (address, image) = self.0.get(&tab.id)?;
        (address == &tab.address).then(|| image.clone())
    }
}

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

    /// The icon of the tab's site, while the tab stays on the site it came with: a page that
    /// changes its address in place (a search, a video, a mail) keeps its icon, as in Chrome.
    pub(super) fn get(&self, tab: &Tab) -> Option<Arc<RenderImage>> {
        let (address, image) = self.0.get(&tab.id)?;
        same_site(address, &tab.address).then(|| image.clone())
    }

    /// The icon kept under `id` while its page is on the site at `address`: for a page that is
    /// no tab, such as a link's preview.
    pub(super) fn of(&self, id: TabId, address: &str) -> Option<Arc<RenderImage>> {
        let (site, image) = self.0.get(&id)?;
        same_site(site, address).then(|| image.clone())
    }
}

/// Whether two addresses are of the same site (scheme, host and port), which share an icon.
pub(super) fn same_site(one: &str, other: &str) -> bool {
    match (url::Url::parse(one), url::Url::parse(other)) {
        (Ok(one), Ok(other)) => {
            one.scheme() == other.scheme()
                && one.host_str() == other.host_str()
                && one.port_or_known_default() == other.port_or_known_default()
        }
        _ => one == other,
    }
}

#[cfg(test)]
mod tests {
    use super::same_site;

    #[test]
    fn a_site_keeps_its_icon_across_its_own_pages_only() {
        assert!(same_site(
            "https://stackoverflow.com/questions",
            "https://stackoverflow.com/questions/1/why?tab=newest#answer"
        ));
        assert!(same_site(
            "https://example.org/",
            "https://example.org:443/a"
        ));
        assert!(!same_site("https://example.org/", "http://example.org/"));
        assert!(!same_site(
            "https://example.org/",
            "https://www.example.org/"
        ));
        assert!(!same_site(
            "https://example.org/",
            "https://example.org:8443/"
        ));
        assert!(!same_site("https://a.example/", "sid://settings"));
        assert!(same_site("not an address", "not an address"));
    }
}

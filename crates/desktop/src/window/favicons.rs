use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

use browser_core::{Tab, TabId};
use gpui::{RenderImage, Window};

/// How many sites' icons a window remembers for the tabs that come to them.
const SITES_KEPT: usize = 200;

/// The icons of the window's pages, and of the sites it has shown.
#[derive(Default)]
pub(super) struct Favicons {
    /// Each page's icon, with the address of the page it came from.
    tabs: HashMap<TabId, (String, Arc<RenderImage>)>,
    /// The icon of each site the window has shown, the latest last. A tab that comes to one of them shows its
    /// icon from the start of the load, as Chrome does with the icons it keeps.
    sites: VecDeque<(String, Arc<RenderImage>)>,
}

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
        for gone in self.keep(tab, address, image) {
            let _ = window.drop_image(gone);
        }
        true
    }

    pub(super) fn remove(&mut self, id: TabId, window: &mut Window) {
        if let Some(image) = self.forget(id) {
            let _ = window.drop_image(image);
        }
    }

    /// The icon of the tab's site: the one its page sent while the tab stays on the site it came with (a page
    /// that changes its address in place, such as a search, a video or a mail, keeps its icon, as in Chrome), else
    /// the one the window last had from the site.
    pub(super) fn get(&self, tab: &Tab) -> Option<Arc<RenderImage>> {
        self.of(tab.id, &tab.address)
    }

    /// The icon kept under `id` while its page is on the site at `address`, else the site's: for a page that is
    /// no tab too, such as a link's preview.
    pub(super) fn of(&self, id: TabId, address: &str) -> Option<Arc<RenderImage>> {
        if let Some((site, image)) = self.tabs.get(&id)
            && same_site(site, address)
        {
            return Some(image.clone());
        }
        let site = site_of(address)?;
        let (_, image) = self.sites.iter().rev().find(|(known, _)| *known == site)?;
        Some(image.clone())
    }

    /// Keeps `image` as the icon of the page `tab` at `address` and of its site. The icons no longer kept for
    /// anything, which the window can let go of.
    fn keep(
        &mut self,
        tab: TabId,
        address: String,
        image: Arc<RenderImage>,
    ) -> Vec<Arc<RenderImage>> {
        let mut gone = Vec::new();
        if let Some(site) = site_of(&address) {
            if let Some(at) = self.sites.iter().position(|(known, _)| *known == site)
                && let Some((_, old)) = self.sites.remove(at)
            {
                gone.push(old);
            }
            self.sites.push_back((site, image.clone()));
            while self.sites.len() > SITES_KEPT {
                gone.extend(self.sites.pop_front().map(|(_, old)| old));
            }
        }
        gone.extend(self.tabs.insert(tab, (address, image)).map(|(_, old)| old));
        let mut unused: Vec<Arc<RenderImage>> = Vec::new();
        for image in gone {
            if !self.holds(&image) && !unused.iter().any(|known| Arc::ptr_eq(known, &image)) {
                unused.push(image);
            }
        }
        unused
    }

    /// Forgets the icon of the page `id`; the icon, when nothing else keeps it.
    fn forget(&mut self, id: TabId) -> Option<Arc<RenderImage>> {
        let (_, image) = self.tabs.remove(&id)?;
        (!self.holds(&image)).then_some(image)
    }

    fn holds(&self, image: &Arc<RenderImage>) -> bool {
        self.tabs.values().any(|(_, kept)| Arc::ptr_eq(kept, image))
            || self.sites.iter().any(|(_, kept)| Arc::ptr_eq(kept, image))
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

/// The site an address is on, as `same_site` tells sites apart; none for an address without a host.
fn site_of(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    let host = url.host_str()?;
    let port = url.port_or_known_default().unwrap_or(0);
    Some(format!("{}://{host}:{port}", url.scheme()))
}

#[cfg(test)]
mod tests;

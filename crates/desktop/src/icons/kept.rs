//! The icons of bookmarked sites, kept with the profile, so that a bookmark shows its site's icon
//! from the first draw and after a restart, and follows the site when its icon changes, as in
//! Chrome. Only what is bookmarked is kept: the folder tells nothing about other pages visited.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use browser_core::Bookmark;
use gpui::RenderImage;
use url::Url;

/// The folder of a profile's kept icons.
const FOLDER: &str = "site-icons";
/// A larger picture than this is no icon.
const LARGEST: usize = 256 * 1024;
/// The pages remembered since Sid started, for one that is bookmarked after it sent its icon.
const SEEN: usize = 200;

/// Counts the icons brought from other browsers and devices, which are written past what is held
/// in memory.
static BROUGHT: AtomicU64 = AtomicU64::new(0);

/// An icon's PNG as GPUI draws it.
pub(crate) fn decode(png: &[u8]) -> Option<Arc<RenderImage>> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?;
    let mut frame = image.to_rgba8();
    for pixel in frame.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(frame)])))
}

/// The kept icons of one profile, which all its windows share.
pub(crate) struct KeptIcons {
    folder: PathBuf,
    /// What was read from the folder, by key; `None` where nothing is kept.
    read: RefCell<HashMap<String, Option<Arc<RenderImage>>>>,
    /// [`BROUGHT`] when `read` was last whole.
    brought: Cell<u64>,
    /// The addresses of the pages that sent an icon, with it, the latest last.
    seen: RefCell<VecDeque<(String, Vec<u8>)>>,
}

impl KeptIcons {
    pub(crate) fn new(profile: &Path) -> Self {
        Self {
            folder: profile.join(FOLDER),
            read: RefCell::default(),
            brought: Cell::new(BROUGHT.load(Ordering::Acquire)),
            seen: RefCell::default(),
        }
    }

    /// The icon of the bookmarked page at `address`: its own, else its site's.
    pub(crate) fn of(&self, address: &str) -> Option<Arc<RenderImage>> {
        let url = web(address)?;
        self.held(&page_key(&url))
            .or_else(|| self.held(&site_key(&url)))
    }

    /// The page at `address` sent its icon. It is kept when the page, or its site, is among
    /// `bookmarks`. The images it took the place of, when what is kept changed.
    pub(crate) fn sent(
        &self,
        address: &str,
        png: &[u8],
        bookmarks: &[Bookmark],
    ) -> Option<Vec<Arc<RenderImage>>> {
        let url = web(address)?;
        if png.len() > LARGEST {
            return None;
        }
        {
            let mut seen = self.seen.borrow_mut();
            seen.retain(|(known, _)| known != address);
            seen.push_back((address.to_owned(), png.to_vec()));
            while seen.len() > SEEN {
                seen.pop_front();
            }
        }
        self.keep(&url, png, &Wanted::of(bookmarks))
    }

    /// The bookmarks changed: keeps the icons of what is bookmarked now among the pages seen.
    pub(crate) fn bookmarked(&self, bookmarks: &[Bookmark]) {
        let wanted = Wanted::of(bookmarks);
        for (address, png) in self.seen.borrow().iter() {
            if let Some(url) = web(address) {
                // What it replaces stays with GPUI until Sid quits: bookmarks change rarely.
                let _ = self.keep(&url, png, &wanted);
            }
        }
    }

    fn keep(&self, url: &Url, png: &[u8], wanted: &Wanted) -> Option<Vec<Arc<RenderImage>>> {
        let (page, site) = (page_key(url), site_key(url));
        let keys = [
            wanted.pages.contains(&page).then_some(page),
            wanted.sites.contains(&site).then_some(site),
        ];
        let mut changed = None;
        for key in keys.into_iter().flatten() {
            if write(&self.folder, &key, png) {
                let old = self.read.borrow_mut().remove(&key).flatten();
                changed.get_or_insert_with(Vec::new).extend(old);
            }
        }
        changed
    }

    fn held(&self, key: &str) -> Option<Arc<RenderImage>> {
        let brought = BROUGHT.load(Ordering::Acquire);
        if self.brought.replace(brought) != brought {
            self.read.borrow_mut().clear();
        }
        if let Some(held) = self.read.borrow().get(key) {
            return held.clone();
        }
        let image = std::fs::read(self.folder.join(file_name(key)))
            .ok()
            .and_then(|png| decode(&png));
        self.read.borrow_mut().insert(key.to_owned(), image.clone());
        image
    }
}

/// Keeps the icons read from another browser for the profile whose folder is `profile`, by page
/// address. They fill in only what is missing: an icon a page sent Sid is the newer one.
pub(crate) fn bring(profile: &Path, icons: &[(String, Vec<u8>)]) {
    let folder = profile.join(FOLDER);
    let mut kept = false;
    for (address, png) in icons {
        let Some(url) = web(address) else {
            continue;
        };
        if png.len() > LARGEST || decode(png).is_none() {
            continue;
        }
        for key in [page_key(&url), site_key(&url)] {
            if !folder.join(file_name(&key)).is_file() {
                kept |= write(&folder, &key, png);
            }
        }
    }
    if kept {
        BROUGHT.fetch_add(1, Ordering::Release);
    }
}

/// The keys under which the icons of `bookmarks` are kept: the sites' first.
pub(crate) fn bookmark_keys(bookmarks: &[Bookmark]) -> Vec<String> {
    let wanted = Wanted::of(bookmarks);
    let mut sites: Vec<_> = wanted.sites.into_iter().collect();
    let mut pages: Vec<_> = wanted.pages.into_iter().collect();
    sites.sort_unstable();
    pages.sort_unstable();
    sites.extend(pages);
    sites
}

/// The PNG the profile whose folder is `profile` keeps under `key`.
pub(crate) fn read_kept(profile: &Path, key: &str) -> Option<Vec<u8>> {
    std::fs::read(profile.join(FOLDER).join(file_name(key))).ok()
}

/// Keeps under their keys the icons another device of the account sent.
pub(crate) fn keep_sent(profile: &Path, icons: &[(String, Vec<u8>)]) {
    let folder = profile.join(FOLDER);
    let mut kept = false;
    for (key, png) in icons {
        if png.len() <= LARGEST {
            kept |= write(&folder, key, png);
        }
    }
    if kept {
        BROUGHT.fetch_add(1, Ordering::Release);
    }
}

/// The keys under which the bookmarks' icons are kept.
#[derive(Default)]
struct Wanted {
    pages: HashSet<String>,
    sites: HashSet<String>,
}

impl Wanted {
    fn of(bookmarks: &[Bookmark]) -> Self {
        let mut wanted = Self::default();
        wanted.add(bookmarks);
        wanted
    }

    fn add(&mut self, bookmarks: &[Bookmark]) {
        for bookmark in bookmarks {
            match bookmark {
                Bookmark::Page(page) => self.page(&page.url),
                Bookmark::Folder { pages, folders, .. } => {
                    for page in pages {
                        self.page(&page.url);
                    }
                    self.add(folders);
                }
            }
        }
    }

    fn page(&mut self, address: &str) {
        if let Some(url) = web(address) {
            self.pages.insert(page_key(&url));
            self.sites.insert(site_key(&url));
        }
    }
}

fn web(address: &str) -> Option<Url> {
    Url::parse(address)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
}

/// What a page's own icon is kept under: its address without the part after `#`.
fn page_key(url: &Url) -> String {
    let mut url = url.clone();
    url.set_fragment(None);
    format!("page {url}")
}

/// What a site's icon is kept under: its host, without "www.", which a site often adds or drops
/// on the way to its page, and its port when it is not the usual one.
fn site_key(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    match url.port() {
        Some(port) => format!("site {host}:{port}"),
        None => format!("site {host}"),
    }
}

/// A file name for a key: its FNV-1a hash, the same from one run to the next.
fn file_name(key: &str) -> String {
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}.png")
}

/// Writes `png` under `key` when it is not what is kept there already; whether it did.
fn write(folder: &Path, key: &str, png: &[u8]) -> bool {
    let path = folder.join(file_name(key));
    if std::fs::read(&path).is_ok_and(|kept| kept == png) || decode(png).is_none() {
        return false;
    }
    let written = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&path, png));
    if let Err(error) = &written {
        eprintln!("Sid: could not keep a site's icon: {error}");
    }
    written.is_ok()
}

#[cfg(test)]
mod tests;

//! The list of apps: what an app is and the rules for adding, renaming and removing one.

use super::*;

/// Apps in a profile.
pub const MAX_APPS: usize = 100;
/// The longest an app's name may be, in characters.
pub const LONGEST_NAME: usize = 80;

/// Where an app's window was left, in points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl AppBounds {
    /// The smallest and largest a window may be made.
    pub const SMALLEST: (i32, i32) = (320, 240);
    pub const LARGEST: (i32, i32) = (8192, 6144);

    /// The bounds with a size that is a window's: not smaller than the smallest, not larger than
    /// a screen could hold; a place that is not a number is left at the corner.
    pub fn clamped(self) -> Self {
        Self {
            x: self.x.clamp(-16_384, 16_384),
            y: self.y.clamp(-16_384, 16_384),
            width: self.width.clamp(Self::SMALLEST.0, Self::LARGEST.0),
            height: self.height.clamp(Self::SMALLEST.1, Self::LARGEST.1),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebApp {
    /// Names the app in launchers and files: made from its address, so it is the same wherever
    /// the app is made.
    pub id: String,
    pub name: String,
    /// The address the app opens at.
    pub url: String,
    /// Where its window was left; none until it has been moved or sized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<AppBounds>,
}

impl WebApp {
    /// The origin the app's window stays on: the page it opens at.
    pub fn origin(&self) -> Option<String> {
        origin_of(&self.url)
    }
}

/// An address as an app keeps it: a web address, the start page excluded.
pub fn app_address(address: &str) -> Option<String> {
    web_address(address.trim()).filter(|address| address != NEW_TAB)
}

/// The origin of a web address, as `https://example.com`.
pub fn origin_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https")
        .then(|| url.origin().ascii_serialization())
        .filter(|origin| origin != "null")
}

/// Whether following `address` from a page of an app whose origin is `scope` would leave the
/// app: a web address of another origin.
pub fn leaves(scope: &str, address: &str) -> bool {
    origin_of(address).is_some_and(|origin| origin != scope)
}

/// A short name for an address that stays the same: the first ten digits of its FNV-1a hash.
pub fn app_id(address: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in address.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")[..10].to_owned()
}

fn checked_name(name: &str, address: &str) -> String {
    let name: String = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LONGEST_NAME)
        .collect();
    if !name.is_empty() {
        return name;
    }
    // Without a name, the site's own: its host, without the `www.` every site has.
    Url::parse(address)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_else(|| address.to_owned())
}

/// Makes an app of a site. Its place in the list; the place of the one that is there already
/// when the site is; none when it is not a web address or there are too many.
pub fn add(apps: &mut Vec<WebApp>, name: &str, address: &str) -> Option<usize> {
    let url = app_address(address)?;
    let id = app_id(&url);
    if let Some(found) = apps.iter().position(|app| app.id == id) {
        return Some(found);
    }
    if apps.len() >= MAX_APPS {
        return None;
    }
    apps.push(WebApp {
        name: checked_name(name, &url),
        id,
        url,
        bounds: None,
    });
    Some(apps.len() - 1)
}

pub fn find<'a>(apps: &'a [WebApp], id: &str) -> Option<&'a WebApp> {
    apps.iter().find(|app| app.id == id)
}

pub fn rename(apps: &mut [WebApp], id: &str, name: &str) -> bool {
    let Some(app) = apps.iter_mut().find(|app| app.id == id) else {
        return false;
    };
    let url = app.url.clone();
    app.name = checked_name(name, &url);
    true
}

pub fn remove(apps: &mut Vec<WebApp>, id: &str) -> Option<WebApp> {
    let at = apps.iter().position(|app| app.id == id)?;
    Some(apps.remove(at))
}

/// Remembers where an app's window was left.
pub fn set_bounds(apps: &mut [WebApp], id: &str, bounds: AppBounds) -> bool {
    let bounds = bounds.clamped();
    match apps.iter_mut().find(|app| app.id == id) {
        Some(app) if app.bounds != Some(bounds) => {
            app.bounds = Some(bounds);
            true
        }
        _ => false,
    }
}

use browser_core::{EngineEvent, NEW_TAB, web_address};
use cef::*;

use super::Events;

pub(super) fn request(
    events: &Events,
    browser: Option<&mut Browser>,
    icons: Option<&mut CefStringList>,
) {
    let (Some(browser), Some(icons)) = (browser, icons) else {
        return;
    };
    let Some(address) = browser
        .main_frame()
        .and_then(|frame| web_address(&CefString::from(&frame.url()).to_string()))
        .filter(|url| url != NEW_TAB)
    else {
        return;
    };
    let Some(icon) = std::mem::take(icons)
        .into_iter()
        .find_map(|url| web_address(&url).filter(|url| url != NEW_TAB))
    else {
        return;
    };
    if let Some(host) = browser.host() {
        let mut callback = Favicon::new(events.clone(), address);
        host.download_image(
            Some(&CefString::from(icon.as_str())),
            1,
            32,
            0,
            Some(&mut callback),
        );
    }
}

wrap_download_image_callback! {
    struct Favicon { events: Events, address: String }
    impl DownloadImageCallback {
        fn on_download_image_finished(&self, _url: Option<&CefString>, _status: i32, image: Option<&mut Image>) {
            // CEF answers nothing unless it may write the size: with no place for the width and
            // the height, no tab ever got its site's icon (2026-12-11).
            let (mut width, mut height) = (0, 0);
            if let Some(data) = image.and_then(|image| image.as_png(1., 1, Some(&mut width), Some(&mut height)))
                && (1..=16_384).contains(&data.size())
            {
                let mut png = vec![0; data.size()];
                if data.data(Some(&mut png), 0) == png.len() {
                    self.events.send(EngineEvent::Favicon {
                        tab: self.events.id(),
                        address: self.address.clone(),
                        png,
                    });
                }
            }
        }
    }
}

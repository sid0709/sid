//! Preview Link, in a link's menu, or a link held pressed or clicked with Shift and Option: the
//! link opens in a preview over the page, as Chrome's does, and no tab is made for it. The page
//! the person was on stays dimmed behind it. Open in New Tab keeps the preview's page as a tab of
//! its own, as it is; a press beside the preview, Escape or its close button closes it.
//!
//! The preview's page is kept under an id reserved from the window's tabs (`Tabs::reserve_id`),
//! as a popup's page is, so that keeping it only adds its tab: the page itself goes on as it was.
//! While the preview is open its page is the engine's page in front, in the rectangle the modal
//! draws for it; the tab's own page is hidden behind a picture of it taken as the preview opened.

mod events;
mod modal;

use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use browser_core::{EngineEvent, Navigation, TabId, web_address};
use engine_cef::{PageRequest, Viewport};
use gpui::{AppContext as _, Context, RenderImage, Task, Window};
use raw_window_handle::HasWindowHandle;

use super::{BrowserWindow, page_interaction::PageInteraction};

/// How long the preview waits for its picture of the page behind before it opens without one.
const PICTURE_WAIT: Duration = Duration::from_millis(500);
/// The widest the picture of the page behind is kept: it is drawn dimmed, and only as large as
/// the page area.
const PICTURE_WIDTH: u32 = 1800;

/// A link's preview, from the moment it is asked for until it is closed or kept as a tab.
pub(super) struct LinkPreview {
    /// The id the preview's page is kept under, which becomes its tab's if it is kept.
    page: TabId,
    /// The tab the link was in: the preview shares its container, and a kept preview's tab
    /// goes right after it.
    from: TabId,
    address: String,
    title: String,
    navigation: Navigation,
    /// The page behind, as it was when the preview opened, drawn dimmed behind the preview.
    backdrop: Option<Arc<RenderImage>>,
    /// The preview is on show. Until then the picture of the page behind is being taken.
    shown: bool,
    /// Where the modal last drew the preview's page.
    bounds: Rc<Cell<Option<Viewport>>>,
    _picture: Option<Task<()>>,
}

impl BrowserWindow {
    pub(crate) fn preview_link(
        &mut self,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if web_address(&address).is_none() {
            return;
        }
        // A preview open already gives way to the new one.
        self.close_link_preview(window, cx);
        self.close_popup(window, cx);
        let Some((from, container)) = self
            .tabs
            .active()
            .filter(|_| !self.full_agent)
            .map(|tab| (tab.id, tab.container.clone()))
        else {
            self.open_url(address, true, window, cx);
            return;
        };
        let page = self.tabs.reserve_id();
        // The preview's page keeps its cookies where the page of its link keeps them.
        self.engine.set_container(page, container.as_deref());
        // It starts loading at once, out of sight, while the page behind is pictured.
        if let (Some(viewport), Ok(parent)) = (
            self.viewport.bounds(),
            HasWindowHandle::window_handle(window),
        ) && let Err(error) = self.engine.preload(page, &address, parent, viewport)
        {
            eprintln!("Sid: the link's preview could not start its page: {error}");
        }
        // A page of the web is pictured first; the start page is drawn by Sid itself and stays
        // where it is under the dimming. A split view's two pages are not pictured as one.
        let pictured = !self.shows_start_page()
            && !self.shows_renderer_exit_page()
            && self.tabs.split_partner(from).is_none()
            && self.engine.has_page(from);
        let picture = pictured.then(|| self.picture_page_behind(from, page, window, cx));
        self.link_preview = Some(LinkPreview {
            page,
            from,
            address,
            title: String::new(),
            navigation: Navigation {
                loading: true,
                ..Navigation::default()
            },
            backdrop: None,
            shown: !pictured,
            bounds: Rc::default(),
            _picture: picture,
        });
        // Escape reaches the window, which closes the preview, rather than the page behind.
        self.engine.focus(false);
        cx.notify();
    }

    /// A link the person held pressed, or clicked with Shift and Option, on a page that is shown:
    /// it is previewed as Preview Link in its menu does. The pages are told whether to watch for
    /// this (`poll_gestures`); a page out of sight has nothing to preview over.
    pub(super) fn peek_link(
        &mut self,
        tab: TabId,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let front = self.tabs.active().is_some_and(|active| active.id == tab);
        let shown = front || self.visible_split_partner() == Some(tab);
        if !self.profile.preferences.gestures.peek_links || self.full_agent || !shown {
            return;
        }
        if !front && self.tabs.activate(tab) {
            self.selection_changed(window, cx);
        }
        self.preview_link(address, window, cx);
    }

    /// Takes a picture of the page in front for the preview `page` to open over, and opens the
    /// preview once it is taken, or after a moment without it.
    fn picture_page_behind(
        &mut self,
        from: TabId,
        page: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let address = self
            .tabs
            .active()
            .map(|tab| tab.address.clone())
            .unwrap_or_default();
        cx.spawn_in(window, async move |view, cx| {
            let request = PageInteraction {
                view,
                tab: from,
                address,
            };
            let encoded = request
                .request(PageRequest::Screenshot, PICTURE_WAIT, cx)
                .await
                .ok()
                .and_then(|mut reply| reply["data"].take().as_str().map(str::to_owned));
            let picture = match encoded {
                Some(encoded) => cx.background_spawn(async move { picture(encoded) }).await,
                None => None,
            };
            let _ = request.view.update_in(cx, |browser, window, cx| {
                match browser.link_preview.as_mut() {
                    Some(preview) if preview.page == page => {
                        preview.backdrop = picture;
                        preview.shown = true;
                        cx.notify();
                    }
                    // The preview closed before its picture came.
                    _ => {
                        if let Some(picture) = picture {
                            let _ = window.drop_image(picture);
                        }
                    }
                }
            });
        })
    }

    /// The preview, while it is on show over the page area.
    fn link_preview_open(&self) -> Option<&LinkPreview> {
        let preview = self.link_preview.as_ref().filter(|preview| preview.shown)?;
        if self.full_agent || self.tab_overview.is_open() || self.private_lock.locked() {
            return None;
        }
        Some(preview)
    }

    /// The preview's page and where the modal drew it, once the modal is drawn: from then on it
    /// is shown in place of the pages behind. Until then the page of the tab stays up, so that
    /// hiding it shows the modal's picture of it and not an empty page area.
    pub(super) fn link_preview_page(&self) -> Option<(TabId, Viewport)> {
        let preview = self.link_preview_open()?;
        Some((preview.page, preview.bounds.get()?))
    }

    /// Shows the preview's page where the modal drew it, in place of the page of the tab in
    /// front. Returns whether a preview is on show, and so takes the place of that page.
    pub(super) fn show_link_preview(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // Another tab was brought to the front: the preview was of a link of the one before.
        if let Some(preview) = &self.link_preview
            && self.tabs.active().is_none_or(|tab| tab.id != preview.from)
        {
            self.close_link_preview(window, cx);
            return false;
        }
        let Some((page, viewport)) = self.link_preview_page() else {
            return false;
        };
        let Some(address) = self
            .link_preview
            .as_ref()
            .map(|preview| preview.address.clone())
        else {
            return false;
        };
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return false;
        };
        match self.engine.show(page, &address, parent, viewport) {
            Ok(changed) => {
                if changed {
                    // The window keeps the keyboard, for Escape; a click in the page takes it.
                    self.engine.focus(false);
                }
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                self.engine.set_overlay(self.viewport.overlay());
            }
            Err(error) => {
                self.close_link_preview(window, cx);
                self.context_error("Could not preview the link", &error.to_string(), window, cx);
                return false;
            }
        }
        true
    }

    /// Closes the preview, and its page. Returns whether one was open.
    pub(super) fn close_link_preview(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(preview) = self.link_preview.take() else {
            return false;
        };
        self.engine.close(preview.page);
        self.favicons.remove(preview.page, window);
        if let Some(picture) = preview.backdrop {
            let _ = window.drop_image(picture);
        }
        cx.notify();
        true
    }

    /// Keeps the preview's page as a tab of its own, right after the tab the link was in, and
    /// shows it. The page goes on as it is.
    fn keep_link_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.link_preview.take() else {
            return;
        };
        if let Some(picture) = preview.backdrop {
            let _ = window.drop_image(picture);
        }
        let page = preview.page;
        if !self
            .tabs
            .adopt_popup(page, preview.from, preview.address.clone(), false)
        {
            // The id could not be taken: the link opens in a tab of its own, from the start.
            self.engine.close(page);
            self.favicons.remove(page, window);
            self.open_url(preview.address, true, window, cx);
            return;
        }
        if !preview.title.is_empty() {
            self.tabs.apply(EngineEvent::Title(page, preview.title));
        }
        self.tabs
            .apply(EngineEvent::Navigation(page, preview.navigation));
        self.selection_changed(window, cx);
        self.focus_page(window);
        cx.notify();
    }

    /// The preview's page closed by itself (`window.close()`): the preview goes with it.
    pub(super) fn forget_link_preview(&mut self, tab: TabId, window: &mut Window) {
        if self
            .link_preview
            .as_ref()
            .is_some_and(|preview| preview.page == tab)
            && let Some(preview) = self.link_preview.take()
            && let Some(picture) = preview.backdrop
        {
            let _ = window.drop_image(picture);
        }
    }
}

/// The picture of the page behind, from the JPEG the page's screenshot gave, no wider than
/// `PICTURE_WIDTH`, with its channels in the order GPUI draws them in.
pub(in crate::window) fn picture(encoded: String) -> Option<Arc<RenderImage>> {
    if encoded.len() > 32 * 1024 * 1024 {
        return None;
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    let mut image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).ok()?;
    if image.width() > PICTURE_WIDTH {
        let height = (u64::from(image.height()) * u64::from(PICTURE_WIDTH)
            / u64::from(image.width()))
        .max(1) as u32;
        image = image.resize_exact(PICTURE_WIDTH, height, image::imageops::FilterType::Triangle);
    }
    let mut buffer = image.to_rgba8();
    for pixel in buffer.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    use super::{PICTURE_WIDTH, picture};

    fn jpeg(width: u32, height: u32) -> String {
        let image = image::RgbImage::from_pixel(width, height, image::Rgb([200, 40, 10]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        STANDARD.encode(bytes)
    }

    #[test]
    fn a_large_picture_is_made_smaller_and_keeps_its_shape() {
        let picture = picture(jpeg(3600, 2000)).expect("a picture");
        let size = picture.size(0);
        assert_eq!(size.width.0 as u32, PICTURE_WIDTH);
        assert_eq!(size.height.0, 1000);
    }

    #[test]
    fn a_small_picture_keeps_its_size() {
        let picture = picture(jpeg(800, 500)).expect("a picture");
        let size = picture.size(0);
        assert_eq!((size.width.0, size.height.0), (800, 500));
    }

    #[test]
    fn what_is_not_a_picture_gives_none() {
        assert!(picture("not base64 at all!".into()).is_none());
        assert!(picture(STANDARD.encode(b"plain words")).is_none());
    }
}

use std::{collections::VecDeque, sync::Arc, time::Duration};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use browser_core::TabId;
use engine_cef::{Engine, PageRequest};
use gpui::{AppContext as _, Context, Pixels, Point, RenderImage, Task, Timer, Window};

use super::{BrowserWindow, page_interaction::PageInteraction};

const CACHE_SIZE: usize = 12;
/// The memory above which the card always shows it, counted in the task manager's megabytes.
const LARGE: u64 = 800 * 1_048_576;
/// How soon the card looks again for a memory that Chromium has not measured yet, and how often
/// once it has one: Chromium measures every second or two.
const SEARCH: Duration = Duration::from_millis(300);
const FOLLOW: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct TabPreviews {
    captures: VecDeque<(TabId, String, Arc<RenderImage>)>,
    hover: Option<TabId>,
    card: Option<(TabId, Point<Pixels>, Option<u64>)>,
    capture: Option<Task<()>>,
    delay: Option<Task<()>>,
    /// Keeps the memory on the card current while it is up (`follow_tab_memory`).
    follow: Option<Task<()>>,
}

pub(super) struct Preview {
    pub tab: TabId,
    pub anchor: Point<Pixels>,
    pub image: Option<Arc<RenderImage>>,
    pub memory: Option<u64>,
}

impl BrowserWindow {
    pub(super) fn capture_tab_preview(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.active().filter(|tab| tab.id == id) else {
            return;
        };
        if self.full_agent
            || !self.profile.preferences.tab_previews.images
            || browser_core::site_origin(&tab.address).is_none()
        {
            return;
        }
        let address = tab.address.clone();
        self.tab_previews.capture = Some(cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view,
                tab: id,
                address,
            };
            let Ok(mut response) = page
                .request(PageRequest::Screenshot, Duration::from_secs(4), cx)
                .await
            else {
                return;
            };
            let Some(encoded) = response["data"].take().as_str().map(str::to_owned) else {
                return;
            };
            let image = cx.background_spawn(async move { thumbnail(encoded) }).await;
            let _ = page.view.update_in(cx, |browser, window, cx| {
                let current = browser
                    .tabs
                    .iter()
                    .any(|tab| tab.id == id && tab.address == page.address);
                if current
                    && browser.profile.preferences.tab_previews.images
                    && let Some(image) = image
                {
                    browser.discard_tab_preview(id, window);
                    browser
                        .tab_previews
                        .captures
                        .push_front((id, page.address, image));
                    if browser.tab_previews.captures.len() > CACHE_SIZE
                        && let Some((_, _, image)) = browser.tab_previews.captures.pop_back()
                    {
                        let _ = window.drop_image(image);
                    }
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn discard_tab_preview(&mut self, id: TabId, window: &mut Window) {
        self.tab_previews.captures.retain(|(tab, _, image)| {
            if id != *tab {
                return true;
            }
            let _ = window.drop_image(image.clone());
            false
        });
    }

    pub(crate) fn hover_tab(
        &mut self,
        id: TabId,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !hovered && self.tab_previews.hover != Some(id) {
            return;
        }
        self.hide_tab_preview(cx);
        if !hovered || self.popup.is_some() || self.tabs.active().is_some_and(|tab| tab.id == id) {
            return;
        }
        self.tab_previews.hover = Some(id);
        // Chromium measures a page's memory a moment after it is first asked to, so the asking
        // starts as the pointer arrives and the number is there when the card is.
        Engine::watch_tasks();
        self.tab_previews.delay = Some(cx.spawn_in(window, async move |view, cx| {
            Timer::after(Duration::from_millis(550)).await;
            let _ = view.update_in(cx, |browser, window, cx| {
                if browser.tab_previews.hover == Some(id) && browser.popup.is_none() {
                    browser.tab_previews.card =
                        Some((id, window.mouse_position(), browser.engine.tab_memory(id)));
                    browser.follow_tab_memory(id, window, cx);
                    cx.notify();
                }
            });
        }));
    }

    /// Keeps the memory on the card current while it is up: it looks again soon while Chromium has
    /// not measured the page, then as often as Chromium measures.
    fn follow_tab_memory(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_previews.follow = Some(cx.spawn_in(window, async move |view, cx| {
            let mut wait = SEARCH;
            loop {
                Timer::after(wait).await;
                let next = view.update_in(cx, |browser, _, cx| {
                    let (tab, _, shown) = browser.tab_previews.card.as_mut()?;
                    if *tab != id || !browser.tabs.iter().any(|entry| entry.id == id) {
                        return None;
                    }
                    let now = browser.engine.tab_memory(id);
                    if now.is_some() && now != *shown {
                        *shown = now;
                        cx.notify();
                    }
                    Some(if shown.is_some() { FOLLOW } else { SEARCH })
                });
                let Ok(Some(next)) = next else {
                    break;
                };
                wait = next;
            }
        }));
    }

    pub(super) fn hide_tab_preview(&mut self, cx: &mut Context<Self>) {
        self.tab_previews.hover = None;
        self.tab_previews.delay = None;
        self.tab_previews.follow = None;
        if self.tab_previews.card.take().is_some() {
            self.viewport.clear_overlay();
            cx.notify();
        }
    }

    /// The picture the previews keep of a tab's page as it shows now, for the tab overview.
    pub(super) fn overview_picture(&self, tab: &browser_core::Tab) -> Option<Arc<RenderImage>> {
        if !self.profile.preferences.tab_previews.images {
            return None;
        }
        self.tab_previews
            .captures
            .iter()
            .find(|(id, shown, _)| *id == tab.id && *shown == tab.address)
            .map(|(_, _, image)| image.clone())
    }

    pub(super) fn tab_preview(&self) -> Option<Preview> {
        let (tab, anchor, memory) = self.tab_previews.card?;
        if self.popup.is_some()
            || self.full_agent
            || self.tabs.active().is_some_and(|active| active.id == tab)
        {
            return None;
        }
        let address = &self.tabs.iter().find(|entry| entry.id == tab)?.address;
        let image = if self.profile.preferences.tab_previews.images {
            self.tab_previews
                .captures
                .iter()
                .find(|(id, shown, _)| *id == tab && shown == address)
                .map(|(_, _, image)| image.clone())
        } else {
            None
        };
        let memory = memory
            .filter(|memory| *memory >= LARGE || self.profile.preferences.tab_previews.memory);
        Some(Preview {
            tab,
            anchor,
            image,
            memory,
        })
    }
}

fn thumbnail(encoded: String) -> Option<Arc<RenderImage>> {
    if encoded.len() > 16 * 1024 * 1024 {
        return None;
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    let buffer = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).ok()?;
    let mut buffer = buffer.thumbnail(610, 360).to_rgba8();
    for pixel in buffer.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

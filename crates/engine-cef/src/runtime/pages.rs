use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use browser_core::{TabId, navigation_address};
use cef::*;
use raw_window_handle::WindowHandle;

use crate::{Viewport, client, host, page::Page, scheme::InternalPages};

use super::{Engine, ProxyRoute};

impl Engine {
    /// Puts the page of `id` in front. Returns whether it came there now. The page of another tab
    /// leaves at once, also while this one is not made yet, or cannot be made: it stood there under
    /// the name of the tab that was picked.
    pub fn show(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<bool> {
        let made = self.ensure_page(id, address, parent, viewport);
        if !matches!(made, Ok(true)) {
            if self.active != Some(id) {
                self.hide_active();
            }
            return made;
        }
        self.background.remove(&id);
        let changed = self.active != Some(id);
        if changed {
            self.hide_active();
            if let Some(page) = self.pages.get(&id) {
                page.set_foreground(true);
            }
            self.active = Some(id);
            self.name_stray_target();
        }
        Ok(changed)
    }

    pub fn prepare_background(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<()> {
        // Move a previously visible run page before its old slot is hidden. Its macOS child
        // can stay ordered in, and windowless CEF still lays out and paints the page.
        if self.ensure_page(id, address, parent, parked_viewport(viewport))?
            && let Some(page) = self.pages.get(&id)
            && self.background.insert(id)
        {
            if self.active == Some(id) {
                self.active = None;
                self.permissions.cancel(id);
            }
            if self.secondary == Some(id) {
                self.secondary = None;
            }
            page.set_background(true);
            page.agent_frames(true);
        }
        Ok(())
    }

    /// Starts a link opened in the background so that it loads now. The page is parked outside
    /// the window, as the background run page is, so the current page stays in front. Only a
    /// page that does not exist yet is started; the run pages and open pages are left alone.
    pub fn preload(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<()> {
        if self.pages.contains_key(&id) {
            return Ok(());
        }
        if self.ensure_page(id, address, parent, parked_viewport(viewport))?
            && let Some(page) = self.pages.get(&id)
        {
            page.set_background(true);
        }
        Ok(())
    }

    /// Whether the tab's page is parked beside the window (`prepare_background`), where it is
    /// still laid out and painted out of sight.
    pub fn is_parked(&self, id: TabId) -> bool {
        self.background.contains(&id) && self.pages.contains_key(&id)
    }

    pub fn release_background(&mut self, id: TabId) {
        if self.background.remove(&id)
            && let Some(page) = self.pages.get(&id)
        {
            page.set_background(false);
        }
    }

    pub fn retain_background(&mut self, keep: impl Fn(TabId) -> bool) {
        let pages = &self.pages;
        self.background.retain(|id| {
            if keep(*id) {
                return true;
            }
            if let Some(page) = pages.get(id) {
                page.set_background(false);
            }
            false
        });
    }

    /// Approves a file dropped on the window where no page is under it (the start page, the tab
    /// strip): a tab may start at the address returned. None for a path that names no file.
    pub fn approve_dropped_file(&self, path: &std::path::Path) -> Option<String> {
        self.drops.approve_path(path)
    }

    /// `address` as the start of a tab when it is a file dropped on Sid, and a note in the
    /// diagnostics log either way for a file (never which one).
    fn dropped_file_start(&self, address: &str) -> Option<String> {
        if !address.starts_with("file:") {
            return None;
        }
        let approved = self.drops.approves(address);
        crate::diagnostics::line(
            "drop",
            if approved {
                "a tab starts at a dropped file"
            } else {
                "a tab's file address was never dropped: not opened"
            },
        );
        approved.then(|| address.to_owned())
    }

    pub fn has_page(&self, id: TabId) -> bool {
        self.pages.contains_key(&id)
    }

    /// The requests the blocker stopped on a tab's page since it began, and those the page
    /// made.
    pub fn shield_counts(&self, id: TabId) -> (u32, u32) {
        self.pages
            .get(&id)
            .map_or((0, 0), |page| page.counts.read())
    }

    pub(super) fn ensure_context(&mut self) -> io::Result<()> {
        if self.context.is_none() {
            let context = self.group.acquire()?;
            if let Some(provider) = &self.page_provider {
                self.internal_pages = Some(InternalPages::new(provider.clone())?);
            }
            self.context = Some(context);
        }
        Ok(())
    }

    /// Makes the profile's context ready for a page: Chromium has set it up, and its
    /// proxy, when it has one, is in place. False until then, so that no page goes out
    /// before it.
    pub(super) fn context_ready(&mut self) -> io::Result<bool> {
        self.ensure_context()?;
        if !self.group.initialized() || self.group.network.route() == ProxyRoute::Pending {
            return Ok(false);
        }
        if !self.group.configured()
            && let Some(context) = &self.context
        {
            self.group.configure(
                context,
                &self.site_preferences,
                &self.web_preferences,
                self.guest,
            )?;
        }
        Ok(true)
    }

    pub(super) fn ensure_page(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<bool> {
        if !self.runtime.0.ready.load(Ordering::Acquire) {
            return Ok(false);
        }
        self.popups.set_parent(parent.as_raw());
        // A page of Chrome style whose window is made waits here for its browser.
        #[cfg(target_os = "macos")]
        if self.chrome_pending.contains_key(&id) && !self.finish_chrome_page(id)? {
            return Ok(false);
        }
        if !self.pages.contains_key(&id) && !self.adopt_popup(id, parent, viewport)? {
            // A popup's page is being made for this tab: it is taken in once it is.
            if self.popups.is_waiting(id) {
                return Ok(false);
            }
            let Some((mut context, routes)) = self.page_context(id)? else {
                return Ok(false);
            };
            let target = match self.start_overrides.remove(&id) {
                Some(address) => address,
                // A page of an extension (its welcome page, its options) opens in a tab as Chromium
                // opens it in one.
                None => navigation_address(address)
                    // A file dropped on Sid opens in a tab of its own, at its own address.
                    .or_else(|| self.dropped_file_start(address))
                    .or_else(|| crate::extensions::extension_page_address(address))
                    .ok_or_else(|| io::Error::other("Unsupported starting address"))?,
            };
            let platform = host::PageHost::new(parent, viewport)?;
            let accepts_focus = Arc::new(AtomicBool::new(false));
            let counts: Arc<crate::scheme::PageCounts> = Arc::default();
            let events = client::Events::new(
                id,
                self.sender.clone(),
                self.permissions.clone(),
                self.popups.link(),
            );
            events.set_store_words(!self.guest && !self.group.private);
            events.set_scope(self.app_scope.clone());
            events.set_drops(self.drops.clone());
            let mut client = client::new(
                events.clone(),
                self.internal_pages
                    .as_ref()
                    .map(|pages| (routes, pages.clone())),
                self.downloads.clone(),
                accepts_focus.clone(),
                crate::scheme::PageRules {
                    https: self.https.clone(),
                    upgraded: Arc::default(),
                    styles: self.styles.clone(),
                    user_agent: self.user_agent.clone(),
                    blocks_ads: self.group.network.blocks_ads.clone(),
                    counts: counts.clone(),
                    tally: if self.guest || self.group.private {
                        Arc::default()
                    } else {
                        self.group.network.tally.clone()
                    },
                    store_words: events.store_words_switch(),
                },
                self.drops.clone(),
                #[cfg(target_os = "linux")]
                platform.render_state(),
            );
            let web = &self.web_preferences;
            let settings = BrowserSettings {
                standard_font_family: CefString::from(web.standard_font.as_str()),
                serif_font_family: CefString::from(web.serif_font.as_str()),
                sans_serif_font_family: CefString::from(web.sans_serif_font.as_str()),
                fixed_font_family: CefString::from(web.fixed_font.as_str()),
                default_font_size: i32::from(web.font_size),
                minimum_font_size: i32::from(web.minimum_font_size),
                background_color: 0xff_ff_ff_ff,
                #[cfg(target_os = "linux")]
                windowless_frame_rate: 30,
                ..Default::default()
            };
            // Chrome style on a Mac is a window of Views over the page: its browser comes later.
            // A window that cannot be made to look like part of the tab (its frame stays) is not
            // tried again: this page and the ones after it are made as before.
            #[cfg(target_os = "macos")]
            let mut platform = platform;
            #[cfg(target_os = "macos")]
            if crate::runtime_style::chrome() {
                match platform.start_chrome(
                    &mut client,
                    &target,
                    &settings,
                    &mut context,
                    events.popups(),
                ) {
                    Ok(()) => {
                        self.hold_chrome_page(id, target, platform, events, accepts_focus, counts)?;
                        return Ok(false);
                    }
                    Err(error) => {
                        eprintln!(
                            "Sid: a page of Chrome style could not be made ({error}); pages are made in Alloy style from now on."
                        );
                        crate::runtime_style::refuse_chrome();
                    }
                }
            }
            let browser = browser_host_create_browser_sync(
                Some(&platform.window_info()),
                Some(&mut client),
                Some(&CefString::from(target.as_str())),
                Some(&settings),
                None,
                Some(&mut context),
            )
            .ok_or_else(|| io::Error::other("CEF could not create the page"))?;
            let page = Page::new(browser, platform, accepts_focus, events, counts);
            page.set_foreground(false);
            self.apply_zoom(&page, &target);
            self.pages.insert(id, page);
            if self.has_identity() {
                self.apply_identity(id);
            }
        }
        if let Some(page) = self.pages.get_mut(&id) {
            page.resize(viewport);
        }
        Ok(true)
    }

    /// Takes a popup's page, made parked in the window, into its tab: it keeps its opener.
    /// False when the tab has no such page.
    fn adopt_popup(
        &mut self,
        id: TabId,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<bool> {
        let Some((parts, browser)) = self.popups.take_made(id) else {
            return Ok(false);
        };
        // Closed meanwhile: its tab goes with the close it reported.
        let Some(page_host) = browser.host() else {
            return Ok(false);
        };
        #[cfg(target_os = "macos")]
        let platform = match self.popups.take_window(id) {
            Some(window) => host::PageHost::adopt_chrome(parent, viewport, window)?,
            None => host::PageHost::adopt(parent, viewport, &page_host)?,
        };
        #[cfg(not(target_os = "macos"))]
        let platform = host::PageHost::adopt(parent, viewport, &page_host)?;
        let page = Page::new(
            browser,
            platform,
            parts.accepts_focus,
            parts.events,
            parts.counts,
        );
        page.set_foreground(false);
        // The popup shares its opener's storage.
        if let Some(name) = self.containers.get(&parts.opener).cloned() {
            self.containers.insert(id, name);
        }
        self.apply_zoom(&page, &page.address());
        self.pages.insert(id, page);
        if self.has_identity() {
            self.apply_identity(id);
        }
        Ok(true)
    }
}

fn parked_viewport(viewport: Viewport) -> Viewport {
    #[cfg(target_os = "windows")]
    let [left, top, right, bottom] = viewport.pixels;
    Viewport {
        x: -viewport.width.max(1) - 1,
        y: 0,
        #[cfg(target_os = "windows")]
        pixels: [left - right - 1, 0, -1, bottom - top],
        ..viewport
    }
}

#[cfg(test)]
mod background_tests {
    use super::*;

    #[test]
    fn a_parked_page_keeps_its_viewport_size_and_stays_outside_the_parent() {
        let visible = Viewport::at([170., 48., 780., 680.], 2.);
        let parked = parked_viewport(visible);
        assert!(parked.x + parked.width < 0);
        assert_eq!(parked.y, 0);
        assert_eq!((parked.width, parked.height, parked.scale), (780, 680, 2.));
        #[cfg(target_os = "windows")]
        assert_eq!(parked.pixels, [-1561, 0, -1, 1360]);
    }
}

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use browser_core::{SitePreferences, TabId, navigation_address};
use cef::*;
use raw_window_handle::WindowHandle;

use crate::{Viewport, client, host, page::Page, scheme::InternalPages};

use super::{Engine, preferences};

impl Engine {
    pub fn show(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<bool> {
        self.hide_background();
        if !self.ensure_page(id, address, parent, viewport)? {
            return Ok(false);
        }
        let changed = self.active != Some(id);
        if changed {
            self.hide_active();
            if let Some(page) = self.pages.get(&id) {
                page.set_foreground(true);
            }
            self.active = Some(id);
        }
        Ok(changed)
    }

    pub fn prepare_background(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        mut viewport: Viewport,
    ) -> io::Result<()> {
        // Park native views outside the window. Keeping the renderer visible also
        // lets a windowless CEF page continue layout while GPUI omits its frames.
        viewport.x = -viewport.width.max(1) - 1;
        viewport.y = 0;
        if self.background != Some(id) {
            self.hide_background();
        }
        if self.ensure_page(id, address, parent, viewport)?
            && self.background != Some(id)
            && let Some(page) = self.pages.get(&id)
        {
            page.set_background(true);
            self.background = Some(id);
        }
        Ok(())
    }

    pub fn hide_background(&mut self) {
        if let Some(page) = self.background.take().and_then(|id| self.pages.get(&id)) {
            page.set_background(false);
        }
    }

    pub fn has_page(&self, id: TabId) -> bool {
        self.pages.contains_key(&id)
    }

    pub(super) fn ensure_context(&mut self) -> io::Result<()> {
        if self.context.is_none() {
            let (context, created) = self.group.acquire()?;
            if created {
                preferences::apply_site_preferences(
                    &context,
                    &SitePreferences::default(),
                    &self.site_preferences,
                    self.guest,
                );
                preferences::apply_web_preferences(&context, None, &self.web_preferences);
            }
            if let Some(provider) = &self.page_provider {
                self.internal_pages = Some(InternalPages::new(
                    provider.clone(),
                    self.downloads.clone(),
                )?);
            }
            self.context = Some(context);
        }
        Ok(())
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
        if !self.pages.contains_key(&id) {
            self.ensure_context()?;
            let target = navigation_address(address)
                .ok_or_else(|| io::Error::other("Unsupported starting address"))?;
            let platform = host::PageHost::new(parent, viewport)?;
            let accepts_focus = Arc::new(AtomicBool::new(false));
            let events = client::Events::new(id, self.sender.clone(), self.permissions.clone());
            let mut client = client::new(
                events.clone(),
                self.internal_pages
                    .as_ref()
                    .map(|pages| (self.group.routes.clone(), pages.clone())),
                self.downloads.clone(),
                accepts_focus.clone(),
                self.https_only.clone(),
                self.shields.clone(),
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
            let browser = browser_host_create_browser_sync(
                Some(&platform.window_info()),
                Some(&mut client),
                Some(&CefString::from(target.as_str())),
                Some(&settings),
                None,
                self.context.as_mut(),
            )
            .ok_or_else(|| io::Error::other("CEF could not create the page"))?;
            let page = Page::new(browser, platform, accepts_focus, events);
            page.set_foreground(false);
            self.apply_zoom(&page, &target);
            self.pages.insert(id, page);
        }
        if let Some(page) = self.pages.get_mut(&id) {
            page.resize(viewport);
        }
        Ok(true)
    }
}

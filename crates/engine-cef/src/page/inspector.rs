//! A page's Developer Tools: asked for here, and docked beside the page once the window has
//! given them a place. The window decides where that is (`Engine::place_devtools`); the
//! front-end itself is `crate::inspector`.

use std::io;

use super::Page;
use crate::{
    OverlayRect, Viewport, devtools::DevToolsPanel, host::InspectorHost, inspector::Inspector,
};

/// The tools of one page.
#[derive(Default)]
pub(super) struct Docked {
    /// Asked for, and not closed since.
    wanted: bool,
    inspector: Option<Inspector>,
    /// The view the front-end is made in, once there is a place for it.
    host: Option<InspectorHost>,
}

impl Docked {
    /// Whether the tools are up, or on their way.
    pub(super) fn is_open(&self) -> bool {
        self.wanted
    }

    /// Whether Chromium still has the front-end's browser, which a closing page waits for.
    pub(super) fn has_browser(&self) -> bool {
        self.inspector.as_ref().is_some_and(Inspector::has_browser)
    }

    /// Closes the front-end and gives its view up.
    pub(super) fn close(&mut self) {
        if let Some(mut inspector) = self.inspector.take() {
            match &self.host {
                Some(host) => inspector.close(|browser| host.detach_for_close(browser)),
                None => inspector.close(|_| {}),
            }
            // Kept until Chromium has closed it: a closing page waits for the front-end's browser.
            if inspector.has_browser() {
                self.inspector = Some(inspector);
            }
        }
        self.wanted = false;
        self.host = None;
    }

    pub(super) fn set_visible(&self, visible: bool) {
        if let (Some(host), Some(inspector)) = (&self.host, &self.inspector) {
            host.set_visible(inspector.host().as_ref(), visible);
        }
    }

    /// What the window draws over the page region, which the tools' view leaves open too.
    pub(super) fn set_overlay(&mut self, overlay: Option<OverlayRect>) {
        if let (Some(host), Some(inspector)) = (&mut self.host, &self.inspector) {
            host.set_overlay(inspector.host().as_ref(), overlay);
        }
    }
}

impl Page {
    pub(crate) fn devtools_open(&self) -> bool {
        self.docked.is_open()
    }

    /// Asks for the tools on `panel`, with the element at `point` of the page selected when
    /// there is one. Asking again while they are up brings them forward.
    pub(crate) fn open_devtools(
        &mut self,
        panel: DevToolsPanel,
        point: Option<(i32, i32)>,
    ) -> io::Result<()> {
        let Some(host) = self.host() else {
            return Ok(());
        };
        self.resume();
        // A front-end that closed itself, or whose process ended, is made again.
        if self.docked.wanted
            && self
                .docked
                .inspector
                .as_ref()
                .is_none_or(Inspector::should_close)
        {
            self.docked.close();
        }
        if !self.docked.wanted {
            self.docked.inspector = Some(Inspector::new(
                &host,
                self.protocol_id.clone(),
                self.events.clone(),
                panel,
            )?);
            self.docked.wanted = true;
        }
        if let Some(inspector) = &mut self.docked.inspector {
            if let Some((x, y)) = point {
                inspector.inspect(x, y);
            } else {
                inspector.show_panel(panel);
            }
        }
        self.focus_devtools();
        Ok(())
    }

    /// The keyboard to the tools. A page of Chrome style is a window of its own over Sid's and has
    /// the keyboard after a click in it, so Sid's window takes it back first; then the front-end's
    /// view takes it from Sid's.
    fn focus_devtools(&self) {
        #[cfg(target_os = "macos")]
        self.platform.focus_chrome();
        if let Some(inspector) = &self.docked.inspector {
            inspector.focus();
        }
    }

    /// The front-end's own switch for picking an element out of the page.
    pub(crate) fn pick_element(&mut self) -> io::Result<()> {
        self.open_devtools(DevToolsPanel::Elements, None)?;
        if let Some(inspector) = &self.docked.inspector {
            inspector.pick_element();
        }
        Ok(())
    }

    pub(crate) fn close_devtools(&mut self) {
        self.docked.close();
    }

    /// Puts the tools where the window has made room for them, or takes them off with `None`
    /// (another tab is shown, or there is no room). The front-end's view is made the first time
    /// it has a place. An error is a front-end that could not be made: the tools are given up.
    pub(crate) fn place_devtools(&mut self, bounds: Option<Viewport>) -> io::Result<()> {
        let Some(host) = self.host() else {
            return Ok(());
        };
        if !self.docked.wanted {
            return Ok(());
        }
        // Closed from inside (its button or keys, a script of its own) or its process ended.
        if self
            .docked
            .inspector
            .as_ref()
            .is_none_or(Inspector::should_close)
        {
            self.docked.close();
            return Ok(());
        }
        // The front-end never came up, or it came up with no page behind it: Chromium's own
        // window is the way out.
        if let Some(reason) = self.docked.inspector.as_ref().and_then(Inspector::stalled) {
            crate::inspector::log::line(&format!(
                "the docked tools are given up ({reason}); Chromium's window opens instead"
            ));
            self.docked.close();
            self.open_devtools_window(None);
            return Ok(());
        }
        let Some(bounds) = bounds else {
            self.docked.set_visible(false);
            return Ok(());
        };
        if self.docked.host.is_none() {
            let view = self.platform.inspector_host(bounds)?;
            let started = match &mut self.docked.inspector {
                Some(inspector) => inspector.start(&host, &view.window_info()),
                None => Ok(()),
            };
            if let Err(error) = started {
                self.docked.host = Some(view);
                self.docked.close();
                return Err(error);
            }
            self.docked.host = Some(view);
            // The tools were asked for: they have the keyboard once they exist.
            self.focus_devtools();
        }
        if let (Some(view), Some(inspector)) = (&mut self.docked.host, &self.docked.inspector) {
            let front = inspector.host();
            view.place(front.as_ref(), bounds);
            view.set_visible(front.as_ref(), true);
        }
        Ok(())
    }
}

use std::{
    io,
    sync::{Arc, mpsc::Sender},
};

use browser_core::{EngineEvent, TabId};
use raw_window_handle::WindowHandle;

use crate::{
    Viewport,
    client::permissions::Permissions,
    popups::PopupLink,
    scheme::{InternalPages, SchemeRoutes},
};

use super::Page;

impl Page {
    pub(crate) fn move_to(
        &mut self,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<()> {
        let Some(host) = self.host() else {
            return Err(io::Error::other("The tab has already closed"));
        };
        self.platform.reparent(&host, parent)?;
        self.set_foreground(false);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.platform.set_overlay(&host, None);
        #[cfg(target_os = "macos")]
        {
            self.platform.set_notch(None);
            self.platform.set_card(None);
        }
        #[cfg(target_os = "windows")]
        self.platform.set_card(&host, None);
        self.resize(viewport);
        Ok(())
    }

    pub(crate) fn retarget(
        &self,
        id: TabId,
        sender: Sender<EngineEvent>,
        permissions: Permissions,
        routes: &SchemeRoutes,
        internal_pages: Option<Arc<InternalPages>>,
        popups: PopupLink,
    ) {
        self.events.retarget(id, sender, permissions, popups);
        if let Some(pages) = internal_pages {
            routes.attach(&self.browser, pages);
        }
    }
}

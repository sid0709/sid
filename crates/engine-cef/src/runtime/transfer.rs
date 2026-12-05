use std::{io, rc::Rc};

use browser_core::TabId;
use raw_window_handle::WindowHandle;

use crate::Viewport;

use super::Engine;

impl Engine {
    /// A separate window using the same browser profile or private session.
    pub fn sibling_window(&self) -> Self {
        Self::with_context(self.runtime.clone(), self.group.clone(), self.guest)
    }

    pub fn move_page(
        &mut self,
        id: TabId,
        target: &mut Self,
        target_id: TabId,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<()> {
        if !self.pages.contains_key(&id) {
            return Ok(());
        }
        if !Rc::ptr_eq(&self.group, &target.group) || target.pages.contains_key(&target_id) {
            return Err(io::Error::other(
                "The tab cannot be transferred to this browser",
            ));
        }
        target.ensure_context()?;
        target.popups.set_parent(parent.as_raw());
        self.permissions.cancel(id);
        let routes = self.routes_for(id);
        let Some(page) = self.pages.get_mut(&id) else {
            return Ok(());
        };
        page.move_to(parent, viewport)?;
        page.retarget(
            target_id,
            target.sender.clone(),
            target.permissions.clone(),
            &routes,
            target.internal_pages.clone(),
            target.popups.link(),
        );
        if self.active == Some(id) {
            self.active = None;
        }
        if self.secondary == Some(id) {
            self.secondary = None;
        }
        if self.background == Some(id) {
            self.background = None;
        }
        if let Some(page) = self.pages.remove(&id) {
            target.pages.insert(target_id, page);
            if let Some(name) = self.containers.remove(&id) {
                target.containers.insert(target_id, name);
            }
        }
        Ok(())
    }
}

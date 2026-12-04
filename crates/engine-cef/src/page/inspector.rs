use std::io;

use cef::BrowserHost;

use super::Page;
use crate::inspector::Inspector;

impl Page {
    pub(crate) fn inspect(&mut self, x: i32, y: i32) -> io::Result<()> {
        let Some(host) = self.host() else {
            return Ok(());
        };
        self.resume();
        if self.inspector.as_ref().is_some_and(Inspector::is_closed) {
            self.inspector.take();
        }
        if self.inspector.is_none() {
            let window = self.platform.inspector_window();
            self.inspector = Some(Inspector::open(&host, &window, self.protocol_id.clone())?);
        }
        if let Some(inspector) = &self.inspector {
            inspector.inspect(x, y);
        }
        Ok(())
    }

    pub(super) fn layout_inspector(&mut self, host: &BrowserHost, resized: bool) {
        if let Some(inspector) = &mut self.inspector
            && inspector.should_close()
        {
            inspector.close();
        }
        if self.inspector.as_ref().is_some_and(Inspector::is_closed) {
            self.inspector.take();
        }
        let inspector = self
            .inspector
            .as_ref()
            .filter(|inspector| self.platform.inspector_docked() || inspector.ready_for_layout());
        self.platform
            .layout_children(host, inspector.and_then(Inspector::host).as_ref(), resized);
    }
}

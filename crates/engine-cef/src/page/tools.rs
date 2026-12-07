use browser_core::{EditCommand, NEW_TAB, web_address};
use cef::*;

use super::Page;

impl Page {
    pub(crate) fn history_text(
        &self,
        address: &str,
        script: &str,
    ) -> Option<std::sync::mpsc::Receiver<String>> {
        if self.closing {
            return None;
        }
        crate::history_text::request(&self.browser, address, script)
    }

    pub(crate) fn set_audio_muted(&self, muted: bool) {
        if let Some(host) = self.host()
            && (host.is_audio_muted() != 0) != muted
        {
            host.set_audio_muted(i32::from(muted));
        }
    }

    /// Chromium's own Developer Tools window, which is what CEF makes when it is asked for the
    /// tools: the way out when the docked ones do not come up, and the way on a system that does
    /// not dock them. CEF 156 gives no docking of its own on any system.
    pub(crate) fn open_devtools_window(&self, point: Option<(i32, i32)>) {
        if let Some(host) = self.host() {
            #[cfg(target_os = "windows")]
            let window = WindowInfo {
                runtime_style: RuntimeStyle::ALLOY,
                ..WindowInfo::default().set_as_popup(Default::default(), "Developer Tools")
            };
            #[cfg(not(target_os = "windows"))]
            let window = WindowInfo {
                runtime_style: RuntimeStyle::ALLOY,
                ..Default::default()
            };
            let at = point.map(|(x, y)| Point { x, y });
            host.show_dev_tools(Some(&window), None, None, at.as_ref());
        }
    }

    pub(crate) fn download(&self, address: &str) -> bool {
        let (Some(host), Some(address)) = (self.host(), web_address(address)) else {
            return false;
        };
        if address == NEW_TAB {
            return false;
        }
        host.start_download(Some(&CefString::from(address.as_str())));
        true
    }

    pub(crate) fn run_page_script(&self, script: &str) {
        if !self.closing
            && let Some(frame) = self.browser.main_frame()
        {
            frame.execute_java_script(Some(&CefString::from(script)), None, 0);
        }
    }

    pub(crate) fn edit_context(&self, frame: &str, command: EditCommand) {
        if !self.closing
            && let Some(frame) = self
                .browser
                .frame_by_identifier(Some(&CefString::from(frame)))
        {
            match command {
                EditCommand::Cut => frame.cut(),
                EditCommand::Copy => frame.copy(),
                EditCommand::Paste => frame.paste(),
                EditCommand::SelectAll => frame.select_all(),
            }
        }
    }

    pub(crate) fn source(&self, send: std::sync::mpsc::Sender<String>) -> bool {
        if self.closing {
            return false;
        }
        let Some(frame) = self.browser.main_frame() else {
            return false;
        };
        let mut visitor = Contents::new(send);
        frame.source(Some(&mut visitor));
        true
    }
}

wrap_string_visitor! {
    struct Contents { send: std::sync::mpsc::Sender<String> }

    impl CefStringVisitor {
        fn visit(&self, value: Option<&CefString>) {
            if let Some(value) = value {
                let _ = self.send.send(value.to_string());
            }
        }
    }
}

/// Where Sid does not dock Developer Tools beside the page (Linux, whose pages are painted by the
/// window itself): Chromium's own window opens, and there is nothing to place.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl Page {
    pub(crate) fn devtools_open(&self) -> bool {
        self.host().is_some_and(|host| host.has_dev_tools() != 0)
    }

    pub(crate) fn open_devtools(
        &mut self,
        _panel: crate::devtools::DevToolsPanel,
        point: Option<(i32, i32)>,
    ) -> std::io::Result<()> {
        self.resume();
        self.open_devtools_window(point);
        Ok(())
    }

    pub(crate) fn pick_element(&mut self) -> std::io::Result<()> {
        self.open_devtools(crate::devtools::DevToolsPanel::Elements, None)
    }

    pub(crate) fn close_devtools(&mut self) {
        if let Some(host) = self.host() {
            host.close_dev_tools();
        }
    }

    pub(crate) fn place_devtools(
        &mut self,
        _bounds: Option<crate::Viewport>,
    ) -> std::io::Result<()> {
        Ok(())
    }
}

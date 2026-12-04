use browser_core::{EditCommand, NEW_TAB, web_address};
use cef::*;

use super::Page;

impl Page {
    pub(crate) fn set_audio_muted(&self, muted: bool) {
        if let Some(host) = self.host()
            && (host.is_audio_muted() != 0) != muted
        {
            host.set_audio_muted(i32::from(muted));
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn inspect(&self, x: i32, y: i32) -> std::io::Result<()> {
        if let Some(host) = self.host() {
            #[cfg(target_os = "windows")]
            let mut window =
                WindowInfo::default().set_as_popup(Default::default(), "Developer Tools");
            #[cfg(not(target_os = "windows"))]
            let mut window = WindowInfo::default();
            window.runtime_style = RuntimeStyle::ALLOY;
            host.show_dev_tools(Some(&window), None, None, Some(&Point { x, y }));
        }
        Ok(())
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

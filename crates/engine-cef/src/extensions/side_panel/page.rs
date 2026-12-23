//! What an extension's side panel page tells Sid on Windows: that it has loaded, and the pages it
//! wants opened. The Mac's handlers are its own, in `side_panel.rs`.

use std::{cell::Cell, rc::Rc, time::Duration};

use cef::*;

/// How long the page is given to draw itself once it has loaded.
pub(super) const SETTLE: Duration = Duration::from_millis(60);

wrap_load_handler! {
    struct PanelLoad { loaded: Rc<Cell<bool>> }
    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            if frame.is_some_and(|frame| frame.is_main() == 1) {
                self.loaded.set(true);
            }
        }
    }
}

wrap_life_span_handler! {
    struct PanelLinks {}
    impl LifeSpanHandler {
        // A page the panel opens in a new window or tab is a tab of Sid's, not a window of
        // Chromium's beside it.
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let address = target_url.map(ToString::to_string).unwrap_or_default();
            i32::from(crate::extensions::open_in_sid_tab(&address))
        }
    }
}

wrap_client! {
    pub(super) struct PanelClient { loaded: Rc<Cell<bool>> }
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(PanelLinks::new())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(PanelLoad::new(self.loaded.clone()))
        }
    }
}

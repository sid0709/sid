//! Links a page opens with ⌘, ⇧ or a middle click, and a renderer that ends unexpectedly.

use std::os::raw::c_int;

use browser_core::{EngineEvent, LinkTarget, RendererExit, navigation_address};
use cef::*;

use super::Events;

/// Takes a link the user opened with a modifier key or a middle click, and hands it to the
/// shell. Returns 1 when taken, so that the page itself does not navigate away. Pop-ups and
/// navigations without a user gesture are left to Chromium as before, returning 0.
pub(crate) fn open_from_tab(
    events: &Events,
    target_url: Option<&CefString>,
    disposition: WindowOpenDisposition,
    user_gesture: c_int,
) -> c_int {
    if user_gesture == 0 {
        return 0;
    }
    let target = match disposition {
        WindowOpenDisposition::NEW_BACKGROUND_TAB => LinkTarget::Background,
        WindowOpenDisposition::NEW_FOREGROUND_TAB => LinkTarget::Foreground,
        WindowOpenDisposition::NEW_WINDOW => LinkTarget::Window,
        _ => return 0,
    };
    let Some(address) = target_url.and_then(|url| navigation_address(&url.to_string())) else {
        return 0;
    };
    events.send(EngineEvent::OpenLink(events.id(), address, target));
    1
}

pub(crate) fn render_terminated(events: &Events, status: TerminationStatus) {
    events.send(EngineEvent::RendererTerminated(
        events.id(),
        renderer_exit(status),
    ));
}

fn renderer_exit(status: TerminationStatus) -> RendererExit {
    if status == TerminationStatus::EVICTED_FOR_MEMORY {
        RendererExit::MemoryEviction
    } else {
        RendererExit::Crash
    }
}

// The request handler of a page that has no internal pages, so no shields either.
wrap_request_handler! {
    struct Links { events: Events }
    impl RequestHandler {
        fn on_open_urlfrom_tab(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
        ) -> c_int {
            open_from_tab(&self.events, target_url, target_disposition, user_gesture)
        }

        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _gesture: c_int,
            _redirect: c_int,
        ) -> c_int {
            let main = frame.is_some_and(|frame| frame.is_main() == 1);
            let address = request.map(|request| CefString::from(&request.url()).to_string());
            c_int::from(address.is_some_and(|address| {
                crate::policy::stops_navigation(&self.events, main, &address)
            }))
        }

        fn on_render_process_terminated(
            &self,
            _browser: Option<&mut Browser>,
            status: TerminationStatus,
            _error_code: c_int,
            _error_string: Option<&CefString>,
        ) {
            render_terminated(&self.events, status);
        }
    }
}

pub(crate) fn handler(events: Events) -> RequestHandler {
    Links::new(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_proactive_memory_reclamation_is_an_eviction() {
        assert_eq!(
            renderer_exit(TerminationStatus::EVICTED_FOR_MEMORY),
            RendererExit::MemoryEviction,
        );
        for status in [
            TerminationStatus::PROCESS_CRASHED,
            TerminationStatus::PROCESS_OOM,
            TerminationStatus::PROCESS_WAS_KILLED,
            TerminationStatus::LAUNCH_FAILED,
        ] {
            assert_eq!(renderer_exit(status), RendererExit::Crash);
        }
    }
}

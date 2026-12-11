//! Links a page opens with ⌘, ⇧ or a middle click, and a renderer that ends unexpectedly.

use std::os::raw::c_int;

use browser_core::{EngineEvent, LinkTarget, RendererExit, navigation_address};
use cef::*;

use super::Events;

/// Takes a link the user opened with a modifier key or a middle click, and hands it to the
/// shell. Returns 1 when taken, so that the page itself does not navigate away. Pop-ups and
/// navigations without a user gesture are left to Chromium as before, returning 0. A file dropped
/// on the page is taken with no gesture: Chromium opens what is dropped in a tab of its own
/// (the first in front, the others behind), and a page that is not told how would open it
/// itself, in the tab it fell on or in one nobody sees.
pub(crate) fn open_from_tab(
    events: &Events,
    target_url: Option<&CefString>,
    disposition: WindowOpenDisposition,
    user_gesture: c_int,
) -> c_int {
    let url = target_url.map(ToString::to_string).unwrap_or_default();
    if events.opens_dropped_file(&url, disposition) {
        crate::diagnostics::line(
            "drop",
            &format!("a dropped file opens in a tab ({disposition:?})"),
        );
        return 1;
    }
    if user_gesture == 0 {
        // What a drop that was not taken looks like, by its scheme only (`about` is an address
        // Chromium refused to the page).
        if matches!(
            disposition,
            WindowOpenDisposition::NEW_FOREGROUND_TAB | WindowOpenDisposition::NEW_BACKGROUND_TAB
        ) {
            let scheme = url.split(':').next().unwrap_or_default();
            crate::diagnostics::line(
                "drop",
                &format!(
                    "a tab asked for with no gesture, left to Chromium: {scheme} ({disposition:?})"
                ),
            );
        }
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

/// Whether the navigation of a web app's page is a link that leaves the app: the person followed
/// it (not a redirect, not the page's own script), it is a plain request for an address (a form
/// that is sent keeps going where it was sent), it is for the page itself and not a frame in it,
/// and it is for another origin than the app's. It is then not followed here: the shell is told
/// to open it as a link, and the app's window stays where it was. Sign-in redirects and frames
/// are not links the person followed, so they go on as they were.
pub(crate) fn leaves_app(
    events: &Events,
    main: bool,
    gesture: bool,
    redirect: bool,
    get: bool,
    address: &str,
) -> bool {
    if !main || !gesture || redirect || !get {
        return false;
    }
    let Some(scope) = events.scope() else {
        return false;
    };
    if !browser_core::web_apps::leaves(&scope, address) {
        return false;
    }
    events.send(EngineEvent::OpenLink(
        events.id(),
        address.to_owned(),
        LinkTarget::Foreground,
    ));
    true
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
            gesture: c_int,
            redirect: c_int,
        ) -> c_int {
            let main = frame.is_some_and(|frame| frame.is_main() == 1);
            let get = request
                .as_ref()
                .is_some_and(|request| CefString::from(&request.method()).to_string() == "GET");
            let address = request.map(|request| CefString::from(&request.url()).to_string());
            c_int::from(address.is_some_and(|address| {
                leaves_app(&self.events, main, gesture != 0, redirect != 0, get, &address)
                    || crate::policy::stops_navigation(&self.events, main, &address)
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

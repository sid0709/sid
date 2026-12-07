use browser_core::EngineEvent;
use cef::*;

use super::Events;

/// Brings the active match of a find into view. CEF 158 asks Chromium to activate a match but
/// passes `scroll_to_match` as false (its call was written for a `StartFinding` that had no such
/// parameter), so a match below the fold is selected and never shown. Nothing happens when the
/// match is in view already, or when the page has no selection.
const REVEAL: &str = "(() => {\
  const selection = getSelection();\
  if (!selection || !selection.rangeCount) return;\
  const range = selection.getRangeAt(0);\
  const rect = range.getBoundingClientRect();\
  if (!rect.width && !rect.height) return;\
  const margin = 24;\
  if (rect.top >= margin && rect.bottom <= innerHeight - margin\
      && rect.left >= 0 && rect.right <= innerWidth) return;\
  const node = range.startContainer;\
  const element = node.nodeType === 1 ? node : node.parentElement;\
  if (element) element.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });\
})();";

pub(super) fn new(events: Events) -> FindHandler {
    Search::new(events)
}

thread_local! {
    /// The request and the match each page last brought into view, so that Chromium counting the
    /// matches again after the page changed does not pull the person back to the match.
    static REVEALED: std::cell::RefCell<std::collections::HashMap<i32, (i32, i32)>> =
        std::cell::RefCell::default();
}

/// Whether the match that `(request, active)` names is one `page` has not been shown yet; it is
/// noted as shown when it is not.
fn is_new_match(page: i32, request: i32, active: i32) -> bool {
    REVEALED.with(|revealed| {
        revealed.borrow_mut().insert(page, (request, active)) != Some((request, active))
    })
}

wrap_find_handler! {
    struct Search { events: Events }

    impl FindHandler {
        fn on_find_result(
            &self,
            browser: Option<&mut Browser>,
            identifier: i32,
            count: i32,
            _selection: Option<&Rect>,
            active: i32,
            final_update: i32,
        ) {
            self.events.send(EngineEvent::FindResult { tab: self.events.id(), count, active });
            if active > 0
                && final_update != 0
                && let Some(browser) = browser
                && is_new_match(browser.identifier(), identifier, active)
                && let Some(frame) = browser.focused_frame().or_else(|| browser.main_frame())
            {
                frame.execute_java_script(Some(&CefString::from(REVEAL)), None, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{REVEAL, is_new_match};

    #[test]
    fn a_match_is_brought_into_view_once() {
        // A new search, then the same match counted again after the page changed: once.
        assert!(is_new_match(7, 1, 1));
        assert!(!is_new_match(7, 1, 1));
        // The next match, and a new request that lands on the first match again.
        assert!(is_new_match(7, 2, 2));
        assert!(is_new_match(7, 3, 1));
        // Another page keeps its own.
        assert!(is_new_match(8, 3, 1));
        assert!(!is_new_match(8, 3, 1));
    }

    #[test]
    fn the_reveal_script_only_scrolls_a_match_that_is_out_of_view() {
        // It reads the selection and returns before scrolling when the match is in view.
        assert!(REVEAL.contains("getSelection()"));
        assert!(REVEAL.contains("return;"));
        assert!(REVEAL.contains("scrollIntoView"));
        // One statement, closed: it runs as the whole of an injected script.
        assert!(REVEAL.trim_end().ends_with("})();"));
    }
}

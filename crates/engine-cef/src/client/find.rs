use browser_core::EngineEvent;
use cef::*;

use super::Events;

pub(super) fn new(events: Events) -> FindHandler {
    Search::new(events)
}

wrap_find_handler! {
    struct Search { events: Events }

    impl FindHandler {
        fn on_find_result(
            &self,
            _browser: Option<&mut Browser>,
            _identifier: i32,
            count: i32,
            _selection: Option<&Rect>,
            active: i32,
            _final_update: i32,
        ) {
            self.events.send(EngineEvent::FindResult { tab: self.events.id(), count, active });
        }
    }
}

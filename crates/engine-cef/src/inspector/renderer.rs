use std::{cell::RefCell, collections::HashSet};

use cef::*;

use super::{EXTRA, MESSAGE, frontend_frame};
use crate::devtools::FRONTEND;

pub(crate) fn render_handler() -> RenderProcessHandler {
    InspectorRenderer::new()
}

thread_local! {
    /// The browsers that are Sid's own Developer Tools front-ends. CEF asks the application for its
    /// render process handler every time it needs one, and `render_handler` makes a new one each
    /// time, so what `on_browser_created` learns cannot be kept in the handler: the handler that
    /// hears of a page's context has never heard of its browser. That left the front-end with no
    /// shim at all (nothing it said ever reached Sid, and the tools were given up after a minute:
    /// the first run, 2026-12-07). The render process has one main thread, which every callback
    /// here runs on.
    static INSPECTORS: RefCell<HashSet<i32>> = RefCell::default();
}

/// Notes that browser `id` is a front-end of Sid's own.
fn mark(id: i32) {
    INSPECTORS.with_borrow_mut(|marked| marked.insert(id));
}

/// Forgets browser `id`.
fn unmark(id: i32) {
    INSPECTORS.with_borrow_mut(|marked| marked.remove(&id));
}

/// Whether browser `id` is a front-end of Sid's own, as told to any handler of this process.
fn is_marked(id: i32) -> bool {
    INSPECTORS.with_borrow(|marked| marked.contains(&id))
}

wrap_render_process_handler! {
    struct InspectorRenderer;

    impl RenderProcessHandler {
        fn on_process_message_received(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            source: ProcessId, message: Option<&mut ProcessMessage>,
        ) -> i32 {
            crate::history_text::render(frame.as_deref(), source, message.as_deref())
        }

        fn on_browser_created(&self, browser: Option<&mut Browser>, info: Option<&mut DictionaryValue>) {
            if let Some(browser) = browser
                && info.is_some_and(|info| info.bool(Some(&CefString::from(EXTRA))) != 0)
            {
                mark(browser.identifier());
            }
        }

        fn on_browser_destroyed(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                unmark(browser.identifier());
            }
        }

        fn on_context_created(
            &self, browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let (Some(frame), Some(context)) = (frame, context) else { return; };
            crate::page_bridge::install(frame, context);
            if !frontend_frame(frame)
                || !browser.is_some_and(|browser| is_marked(browser.identifier()))
            {
                return;
            }
            let Some(global) = context.global() else { return; };
            let name = CefString::from("sidInspectorSend");
            let mut handler = SendToBrowser::new();
            let Some(mut function) = v8_value_create_function(Some(&name), Some(&mut handler)) else {
                return;
            };
            global.set_value_bykey(Some(&name), Some(&mut function), V8Propertyattribute::default());
            let mut result: Option<V8Value> = None;
            let mut exception: Option<V8Exception> = None;
            let ran = context.eval(
                Some(&CefString::from(include_str!("frontend.js"))),
                Some(&CefString::from(FRONTEND)), 1, Some(&mut result), Some(&mut exception),
            );
            // A shim that does not run leaves the front-end joined to nothing: the log says so.
            if ran == 0 {
                let why = exception
                    .map(|exception| CefString::from(&exception.message()).to_string())
                    .unwrap_or_default();
                send_to_browser(frame, &format!("log:the shim did not run: {why}"));
            }
        }
    }
}

/// Tells the browser process something about the front-end: its host calls, and the lines of
/// Sid's Developer Tools log (`log:`).
fn send_to_browser(frame: &Frame, payload: &str) {
    if let Some(mut message) = process_message_create(Some(&CefString::from(MESSAGE)))
        && let Some(args) = message.argument_list()
    {
        args.set_string(0, Some(&CefString::from(payload)));
        frame.send_process_message(ProcessId::BROWSER, Some(&mut message));
    }
}

wrap_v8_handler! {
    struct SendToBrowser;

    impl V8Handler {
        fn execute(
            &self, _name: Option<&CefString>, _object: Option<&mut V8Value>,
            args: Option<&[Option<V8Value>]>, _result: Option<&mut Option<V8Value>>,
            _error: Option<&mut CefString>,
        ) -> i32 {
            let Some(value) = args.and_then(|args| args.first()).and_then(Option::as_ref) else {
                return 0;
            };
            let Some(frame) = v8_context_get_current_context().and_then(|context| context.frame()) else {
                return 0;
            };
            if value.is_string() == 0 || !frontend_frame(&frame) {
                return 0;
            }
            send_to_browser(&frame, &CefString::from(&value.string_value()).to_string());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InspectorRenderer, is_marked, mark, unmark};

    #[test]
    fn what_one_handler_learns_every_handler_knows() {
        // CEF makes a handler anew each time it asks for one: the second asks about a browser
        // the first was told of.
        let _first = InspectorRenderer::new();
        mark(41);
        let _second = InspectorRenderer::new();
        assert!(is_marked(41));
        assert!(!is_marked(42));
        unmark(41);
        assert!(!is_marked(41));
    }
}

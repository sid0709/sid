use std::{cell::RefCell, collections::HashSet, rc::Rc};

use cef::*;

use super::{EXTRA, MESSAGE, frontend_frame};
use crate::devtools::FRONTEND;

pub(crate) fn render_handler() -> RenderProcessHandler {
    InspectorRenderer::new(Default::default())
}

wrap_render_process_handler! {
    struct InspectorRenderer { inspectors: Rc<RefCell<HashSet<i32>>> }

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
                self.inspectors.borrow_mut().insert(browser.identifier());
            }
        }

        fn on_browser_destroyed(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                self.inspectors.borrow_mut().remove(&browser.identifier());
            }
        }

        fn on_context_created(
            &self, browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let (Some(frame), Some(context)) = (frame, context) else { return; };
            crate::page_bridge::install(frame, context);
            if !frontend_frame(frame)
                || !browser.is_some_and(|browser| self.inspectors.borrow().contains(&browser.identifier()))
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

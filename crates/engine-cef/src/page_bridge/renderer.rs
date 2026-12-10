//! The renderer side: the bridge function and the script that wraps the page's APIs.

use cef::*;

use super::{MAX_PAYLOAD, MESSAGE};

const FUNCTION: &str = "sidPageBridge";
const SCRIPT: &str = include_str!("../page_bridge.js");

/// Gives a web page's main frame the bridge, then runs the script that wraps Notification
/// and reports media playback. Called as the frame's context is created, before any of the
/// page's scripts; the script removes the global so the page cannot call it directly.
pub(crate) fn install(frame: &Frame, context: &V8Context) {
    let address = CefString::from(&frame.url()).to_string();
    if frame.is_main() != 1
        || !(address.starts_with("http://") || address.starts_with("https://"))
    {
        return;
    }
    let Some(global) = context.global() else {
        return;
    };
    let name = CefString::from(FUNCTION);
    let mut handler = SendToBrowser::new();
    let Some(mut function) = v8_value_create_function(Some(&name), Some(&mut handler)) else {
        return;
    };
    global.set_value_bykey(
        Some(&name),
        Some(&mut function),
        V8Propertyattribute::default(),
    );
    context.eval(
        Some(&CefString::from(SCRIPT)),
        Some(&CefString::from("")),
        1,
        Some(&mut None),
        Some(&mut None),
    );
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
                return 1;
            };
            let Some(frame) = v8_context_get_current_context().and_then(|context| context.frame()) else {
                return 1;
            };
            if value.is_string() == 0 || frame.is_main() != 1 {
                return 1;
            }
            let payload = CefString::from(&value.string_value()).to_string();
            if payload.len() <= MAX_PAYLOAD
                && let Some(mut message) = process_message_create(Some(&CefString::from(MESSAGE)))
                && let Some(args) = message.argument_list()
            {
                args.set_string(0, Some(&CefString::from(payload.as_str())));
                frame.send_process_message(ProcessId::BROWSER, Some(&mut message));
            }
            1
        }
    }
}

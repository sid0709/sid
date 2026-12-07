//! The renderer process's handler where Developer Tools are not embedded.

#![cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]

use cef::*;

pub(crate) fn render_handler() -> RenderProcessHandler {
    BridgeRenderer::new()
}

wrap_render_process_handler! {
    struct BridgeRenderer;

    impl RenderProcessHandler {
        fn on_process_message_received(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            source: ProcessId, message: Option<&mut ProcessMessage>,
        ) -> i32 {
            crate::history_text::render(frame.as_deref(), source, message.as_deref())
        }

        fn on_context_created(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            if let (Some(frame), Some(context)) = (frame, context) {
                super::install(frame, context);
            }
        }
    }
}

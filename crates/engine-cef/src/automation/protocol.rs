//! What each page request asks of DevTools: its method and parameters. Moved from `automation.rs` as it was.

use serde_json::{Value, json};

use super::{FileTarget, PageRequest, SITE_CALL, site_function};

impl PageRequest {
    pub(super) fn protocol(self) -> (&'static str, Value) {
        match self {
            Self::Translation(request) => request.protocol(),
            Self::Interact(request) => request.protocol(),
            Self::Limit(request) => request.protocol(),
            Self::Annotate(request) => request.protocol(),
            Self::Frame => ("Page.getFrameTree", json!({})),
            Self::UserAgent(agent) => (
                "Emulation.setUserAgentOverride",
                json!({ "userAgent": agent }),
            ),
            Self::TimeZone(zone) => (
                "Emulation.setTimezoneOverride",
                json!({ "timezoneId": zone }),
            ),
            // Without `enabled`, DevTools clears the override and the page is as it was.
            Self::ForceDark(true) => (
                "Emulation.setAutoDarkModeOverride",
                json!({ "enabled": true }),
            ),
            Self::ForceDark(false) => ("Emulation.setAutoDarkModeOverride", json!({})),
            Self::NavigationHistory => ("Page.getNavigationHistory", json!({})),
            Self::LayoutMetrics => ("Page.getLayoutMetrics", json!({})),
            Self::Archive => ("Page.captureSnapshot", json!({ "format": "mhtml" })),
            Self::Capture(None) => (
                "Page.captureScreenshot",
                json!({ "format": "png", "fromSurface": true }),
            ),
            Self::Capture(Some((width, height))) => (
                "Page.captureScreenshot",
                json!({
                    "format": "png", "fromSurface": true, "captureBeyondViewport": true,
                    "clip": { "x": 0, "y": 0, "width": width, "height": height, "scale": 1 }
                }),
            ),
            Self::Part { x, y, width, height, scale } => (
                "Page.captureScreenshot",
                json!({
                    "format": "jpeg", "quality": 80, "fromSurface": true, "captureBeyondViewport": true,
                    "clip": { "x": x, "y": y, "width": width, "height": height, "scale": scale }
                }),
            ),
            Self::AsPrinted => ("Emulation.setEmulatedMedia", json!({ "media": "print" })),
            Self::Print => (
                "Page.printToPDF",
                json!({ "printBackground": true, "preferCSSPageSize": true }),
            ),
            Self::GoToHistoryEntry(entry) => {
                ("Page.navigateToHistoryEntry", json!({ "entryId": entry }))
            }
            Self::Function { world, source, argument } => site_function::protocol(world, &source, &argument),
            Self::World(frame_id) => (
                "Page.createIsolatedWorld",
                json!({ "frameId": frame_id, "worldName": "Sid Agent Panel" }),
            ),
            Self::SearchDescription => (
                "Runtime.evaluate",
                json!({
                    "expression": r#"(() => {
                        const link = document.head?.querySelector('link[rel~="search" i][type="application/opensearchdescription+xml" i][href]');
                        return link ? {page: location.href, href: link.href.slice(0, 2049), name: (link.title || document.title).slice(0, 100)} : null;
                    })()"#,
                    "returnByValue": true,
                    "silent": true
                }),
            ),
            Self::LassoPicture {
                x,
                y,
                width,
                height,
            } => (
                "Page.captureScreenshot",
                json!({
                    "format": "jpeg", "quality": 80, "fromSurface": true, "captureBeyondViewport": false,
                    "clip": { "x": x, "y": y, "width": width, "height": height, "scale": (1200.0 / width.max(height)).min(1.0) }
                }),
            ),
            Self::Screenshot => (
                "Page.captureScreenshot",
                json!({ "format": "jpeg", "quality": 80, "fromSurface": true, "captureBeyondViewport": false }),
            ),
            Self::Measure(world) => evaluate(world, "measure", Value::Null),
            Self::Snapshot(world) => {
                let (method, mut params) = evaluate(world, "snapshot", Value::Null);
                let snapshot = params["expression"].as_str().unwrap();
                let frame = include_str!("next_frame.js");
                params["expression"] = json!(format!("({frame})(() => {snapshot})"));
                params["awaitPromise"] = json!(true);
                (method, params)
            }
            Self::Cursor(world, point) => evaluate(world, "cursor", json!(point)),
            Self::Scroll(world, scroll) => evaluate(world, "scroll", scroll),
            Self::Target(world, id, reveal) => evaluate(world, "target", json!([id, reveal])),
            Self::Read(world, id) => evaluate(world, "read", json!(id)),
            Self::Choose(world, option) => evaluate(world, "choose", json!(option)),
            Self::Script { world, operation, args } => evaluate(world, &operation, args),
            Self::Mouse(params) => ("Input.dispatchMouseEvent", params),
            Self::Key(params) => ("Input.dispatchKeyEvent", params),
            Self::IsIdle => (
                "Runtime.evaluate",
                json!({"expression": "document.visibilityState === 'hidden' && navigator.mediaSession?.playbackState !== 'playing' && ![...document.querySelectorAll('audio, video')].some(media => !media.paused && !media.ended)", "returnByValue": true, "silent": true}),
            ),
            Self::IsAudible => (
                "Runtime.evaluate",
                json!({"expression": "[...document.querySelectorAll('audio, video')].some(media => !media.paused && !media.ended && !media.muted) || navigator.mediaSession?.playbackState === 'playing'", "returnByValue": true, "silent": true}),
            ),
            Self::CollectGarbage => ("HeapProfiler.collectGarbage", json!({})),
            Self::ClearCookies => ("Network.clearBrowserCookies", json!({})),
            Self::ClearOrigin(origin) => (
                "Storage.clearDataForOrigin",
                json!({ "origin": origin, "storageTypes": "all" }),
            ),
            Self::Type(text) => ("Input.insertText", json!({ "text": text })),
            Self::Paste(world, args) => evaluate(world, "paste", args),
            Self::InterceptFiles(on) => (
                "Page.setInterceptFileChooserDialog",
                json!({ "enabled": on }),
            ),
            Self::AttachFrames => (
                "Target.setAutoAttach",
                json!({
                    "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true,
                    "filter": [{ "type": "iframe", "exclude": false }]
                }),
            ),
            Self::TakeFileChooser
            | Self::Traffic(_)
            | Self::Asked { .. }
            | Self::ChildFrames
            | Self::FrameWorld { .. }
            | Self::FrameScript { .. } => {
                unreachable!("the transport answers it itself")
            }
            Self::SiteCall(spec) => (
                "Runtime.evaluate",
                json!({
                    "expression": format!("({SITE_CALL})({spec})"),
                    "awaitPromise": true,
                    "returnByValue": true,
                    "silent": true,
                }),
            ),
            Self::FileControl {
                world,
                id,
                role,
                name,
            } => {
                let (method, mut params) = evaluate(world, "file_control", json!([id, role, name]));
                params["returnByValue"] = json!(false);
                (method, params)
            }
            Self::FileDisabled(object) => (
                "Runtime.callFunctionOn",
                json!({
                    "objectId": object,
                    "functionDeclaration": "function() { return !!this.disabled; }",
                    "returnByValue": true,
                    "silent": true,
                }),
            ),
            Self::SetFiles { control, path } => {
                let params = match control {
                    FileTarget::Object(object) => json!({ "files": [path], "objectId": object }),
                    FileTarget::Node(node) => json!({ "files": [path], "backendNodeId": node }),
                };
                ("DOM.setFileInputFiles", params)
            }
        }
    }
}

pub(super) fn evaluate(world: i64, operation: &str, args: Value) -> (&'static str, Value) {
    // The page script is the harness's, the one every platform runs (docs/agent-core.md H3.1).
    // Arguments are JSON data from typed operations.
    let script = sid_harness::page::SCRIPT;
    let expression = format!("({script})({operation:?}, {args})");
    let mut params = json!({ "contextId": world, "expression": expression, "returnByValue": true, "silent": true });
    if sid_harness::page::answers_later(operation) {
        params["awaitPromise"] = json!(true);
    }
    ("Runtime.evaluate", params)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An operation of the page script that answers with a promise (a form filled in, a paste) is waited for, however it is
    /// asked: the answer would be an empty object otherwise.
    #[test]
    fn an_operation_that_answers_later_is_waited_for() {
        let of = |request: PageRequest| request.protocol().1["awaitPromise"].clone();
        let script = |operation: &str| PageRequest::Script { world: 3, operation: operation.into(), args: json!({"entries": []}) };
        assert_eq!((of(script("fill")), of(PageRequest::Paste(3, json!({})))), (json!(true), json!(true)));
        assert_eq!((of(script("input")), of(PageRequest::Measure(3))), (Value::Null, Value::Null));
        assert_eq!(evaluate(3, "fill", Value::Null).1["awaitPromise"], json!(true), "in a frame of another site too");
    }
}

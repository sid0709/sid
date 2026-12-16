//! What an extension asks of a window that Sid draws (Sid's own build of CEF, revision 4:
//! `packaging/cef-build/engine/include/sid_engine.h`): its side panel, opened or closed with
//! `chrome.sidePanel.open()` and `.close()` and the page it set for a tab, and its keyboard
//! shortcuts (`chrome.commands`). Chrome's window gives both; a page of Sid's has neither, so the
//! engine keeps the panel requests for Sid and runs a shortcut when Sid asks about the keys
//! pressed. On stock CEF [`available`] is false and nothing here finds anything.
//!
//! Every call is made on CEF's UI thread.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    sync::OnceLock,
};

use serde_json::Value;

use super::{EXTENSION_PANELS, supports, symbol};

/// What an extension asked of its side panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelRequest {
    /// The page it was asked for.
    pub browser_id: i32,
    pub extension: String,
    /// The panel's page in the extension (may have a query), for an open; empty for a close.
    pub path: String,
    pub open: bool,
    /// Not a panel: the extension asked for the page to be the one in front
    /// (`chrome.tabs.update` with `active`, revision 6).
    pub activate: bool,
}

/// An extension's shortcut, pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyCommand {
    pub extension: String,
    pub command: String,
    /// The command presses the extension's button, which is Sid's to do; any other command was
    /// run by the engine.
    pub action: bool,
}

/// The functions of `sid_engine.h` that this module calls.
struct Api {
    requests: unsafe extern "C" fn() -> *mut c_char,
    serial: unsafe extern "C" fn() -> c_int,
    path: unsafe extern "C" fn(c_int, *const c_char) -> *mut c_char,
    key: unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_char),
}

/// Turns the address `dlsym` found into a function pointer of type `F`.
///
/// # Safety
/// `F` must be the `extern "C"` function pointer type of the function at `address`.
unsafe fn function<F: Copy>(address: *mut c_void) -> F {
    assert_eq!(
        std::mem::size_of::<F>(),
        std::mem::size_of::<*mut c_void>(),
        "a function pointer is not the size of a data pointer here"
    );
    // SAFETY: the sizes are equal (asserted), and the caller says what the address is.
    unsafe { std::mem::transmute_copy::<*mut c_void, F>(&address) }
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    if !supports(EXTENSION_PANELS) {
        return None;
    }
    API.get_or_init(|| {
        let requests = symbol(c"sid_engine_extension_side_panel_requests")?;
        let serial = symbol(c"sid_engine_extension_side_panel_serial")?;
        let path = symbol(c"sid_engine_extension_side_panel_path")?;
        let key = symbol(c"sid_engine_extension_key")?;
        let free = symbol(c"sid_engine_free_string")?;
        // SAFETY: every name is that of an `extern "C"` function of `sid_engine.h`, declared there
        // with exactly these types; the engine reports `extension-panels` only if it carries them.
        unsafe {
            Some(Api {
                requests: function(requests),
                serial: function(serial),
                path: function(path),
                key: function(key),
                free: function(free),
            })
        }
    })
    .as_ref()
}

/// Whether this process's engine hands Sid the side panels and shortcuts of extensions.
pub fn available() -> bool {
    api().is_some()
}

/// Takes the engine's own copy of a text, freeing it.
fn owned(api: &Api, text: *mut c_char) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string the engine allocated.
    let owned = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the engine's own string, freed once by the engine's own function.
    unsafe { (api.free)(text) };
    Some(owned)
}

/// The panel requests since the last call, oldest first; empty on stock CEF.
pub fn requests() -> Vec<PanelRequest> {
    let Some(api) = api() else {
        return Vec::new();
    };
    // SAFETY: a function of no arguments; the UI thread rule is the caller's.
    owned(api, unsafe { (api.requests)() })
        .as_deref()
        .map(parse_requests)
        .unwrap_or_default()
}

/// A number that goes up with every panel request; 0 on stock CEF.
pub fn serial() -> i32 {
    // SAFETY: a function of no arguments; the UI thread rule is the caller's.
    api().map_or(0, |api| unsafe { (api.serial)() })
}

/// The page of extension `extension`'s side panel for the page `browser_id`, as the extension set
/// it for that tab (else its own); None when it has none there.
pub fn panel_path(browser_id: i32, extension: &str) -> Option<String> {
    let api = api()?;
    let extension = CString::new(extension).ok()?;
    // SAFETY: a NUL-terminated string that outlives the call; the text is freed by `owned`.
    owned(api, unsafe { (api.path)(browser_id, extension.as_ptr()) })
        .filter(|path| !path.is_empty())
}

/// The keys `key_code` (Windows virtual key code) with these modifiers, pressed on the page
/// `browser_id`: the extension shortcut they are, run by the engine unless it presses a button.
pub fn key(
    browser_id: i32,
    key_code: i32,
    shift: bool,
    control: bool,
    alt: bool,
    command: bool,
) -> Option<KeyCommand> {
    let api = api()?;
    // SAFETY: plain numbers; the UI thread rule is the caller's; the text is freed by `owned`.
    let text = unsafe {
        (api.key)(
            browser_id,
            key_code,
            c_int::from(shift),
            c_int::from(control),
            c_int::from(alt),
            c_int::from(command),
        )
    };
    owned(api, text).as_deref().and_then(parse_key)
}

fn parse_requests(text: &str) -> Vec<PanelRequest> {
    let Ok(Value::Array(items)) = serde_json::from_str(text) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(PanelRequest {
                browser_id: i32::try_from(item.get("browser")?.as_i64()?).ok()?,
                extension: item.get("extension")?.as_str()?.to_owned(),
                path: item
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                open: item.get("open")?.as_bool()?,
                activate: item.get("kind").and_then(Value::as_str) == Some("activate"),
            })
        })
        .collect()
}

fn parse_key(text: &str) -> Option<KeyCommand> {
    let item: Value = serde_json::from_str(text).ok()?;
    Some(KeyCommand {
        extension: item.get("extension")?.as_str()?.to_owned(),
        command: item.get("command")?.as_str()?.to_owned(),
        action: item.get("action").and_then(Value::as_bool).unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        include_str!("../../../../packaging/cef-build/engine/include/sid_engine.h");

    #[test]
    fn the_header_declares_what_sid_calls() {
        for declaration in [
            "SID_ENGINE_EXPORT char* sid_engine_extension_side_panel_requests(void);",
            "SID_ENGINE_EXPORT int sid_engine_extension_side_panel_serial(void);",
            "SID_ENGINE_EXPORT char* sid_engine_extension_side_panel_path(int browser_id, const char* extension_id);",
            "SID_ENGINE_EXPORT char* sid_engine_extension_key(int browser_id, int key_code, int shift, int control, int alt, int command);",
        ] {
            assert!(HEADER.contains(declaration), "{declaration}");
        }
        let marker = include_str!(
            "../../../../packaging/cef-build/engine/src/common/cef/libcef/browser/sid/sid_engine_info.cc"
        );
        assert!(marker.contains(r#"\"extension-panels\""#));
    }

    #[test]
    fn requests_and_keys_are_read_as_the_engine_writes_them() {
        let requests = parse_requests(
            r#"[{"browser":7,"extension":"abc","path":"sidepanel.html?tabId=3","open":true},
                {"browser":7,"extension":"abc","path":"","open":false},{"browser":"x"}]"#,
        );
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].path, "sidepanel.html?tabId=3");
        assert!(requests[0].open && !requests[1].open);
        assert!(!requests[0].activate);
        let activate = parse_requests(
            r#"[{"browser":9,"extension":"","path":"","open":false,"kind":"activate"}]"#,
        );
        assert!(activate[0].activate);
        assert!(parse_requests("{}").is_empty());
        let key = parse_key(r#"{"extension":"abc","command":"toggle-side-panel","action":false}"#)
            .unwrap();
        assert_eq!(key.command, "toggle-side-panel");
        assert!(!key.action);
        assert!(parse_key("null").is_none());
    }

    #[test]
    fn without_sids_engine_nothing_is_asked() {
        assert!(!available());
        assert!(requests().is_empty());
        assert_eq!(serial(), 0);
        assert_eq!(panel_path(1, "abc"), None);
        assert_eq!(key(1, 69, false, false, false, true), None);
    }
}

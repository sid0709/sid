//! Sid's windows as extensions see them (Sid's own build of CEF, revision 5:
//! `packaging/cef-build/engine/include/sid_engine.h`). Each page of Sid's is a browser of CEF's in
//! a window of its own, so to Chromium's extension system every page was a popup window with one
//! tab. Sid tells the engine which pages each of its windows shows, in its order, which is in
//! front and which window has the focus; extensions then see one normal window per window of
//! Sid's, with its tabs (a tab saver finds them all, `currentWindow` is the window). Sid's tab
//! strips stay Sid's own: the engine only reports them. On stock CEF [`available`] is false.
//!
//! Every call is made on CEF's UI thread.

use std::{
    ffi::{c_int, c_void},
    sync::OnceLock,
};

use super::{EXTENSION_WINDOWS, supports, symbol};

type Layout = unsafe extern "C" fn(c_int, *const c_int, c_int, c_int, c_int) -> c_int;

fn api() -> Option<Layout> {
    static API: OnceLock<Option<Layout>> = OnceLock::new();
    if !supports(EXTENSION_WINDOWS) {
        return None;
    }
    *API.get_or_init(|| {
        let address = symbol(c"sid_engine_window_layout")?;
        assert_eq!(
            std::mem::size_of::<Layout>(),
            std::mem::size_of::<*mut c_void>(),
            "a function pointer is not the size of a data pointer here"
        );
        // SAFETY: the engine exports `int sid_engine_window_layout(int, const int*, int, int, int)`
        // under that name, and reports `extension-windows` only when it carries it.
        Some(unsafe { std::mem::transmute_copy::<*mut c_void, Layout>(&address) })
    })
}

/// Whether this process's engine shows extensions Sid's windows.
pub fn available() -> bool {
    api().is_some()
}

/// Sid's window `window` (above 0) shows the pages `browser_ids` in this order, `active` in front,
/// and has the focus or not; an empty list forgets the window. False on stock CEF.
pub fn layout(window: i32, browser_ids: &[i32], active: i32, focused: bool) -> bool {
    let Some(layout) = api() else { return false };
    let Ok(count) = c_int::try_from(browser_ids.len()) else {
        return false;
    };
    if window <= 0 {
        return false;
    }
    // SAFETY: `browser_ids` outlives the call and has `count` items; the UI thread rule is the
    // caller's.
    unsafe {
        layout(
            window,
            browser_ids.as_ptr(),
            count,
            active,
            c_int::from(focused),
        ) == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_declares_what_sid_calls() {
        let header = include_str!("../../../../packaging/cef-build/engine/include/sid_engine.h");
        assert!(header.contains(
            "SID_ENGINE_EXPORT int sid_engine_window_layout(int window, const int* browser_ids, int count, int active_browser_id, int focused);"
        ));
        let marker = include_str!(
            "../../../../packaging/cef-build/engine/src/common/cef/libcef/browser/sid/sid_engine_info.cc"
        );
        assert!(marker.contains(r#"\"extension-windows\""#));
    }

    #[test]
    fn without_sids_engine_nothing_is_told() {
        assert!(!available());
        assert!(!layout(1, &[3, 4], 3, true));
    }
}

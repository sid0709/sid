//! An extension's `chrome.storage` as Chrome Sync reaches it: Sid's own build of CEF (revision 3)
//! adds `sid_engine_extension_storage_read`, `_write`, `_changes` and `_serial`
//! (`packaging/cef-build/engine/include/sid_engine.h`). Sid reads an extension's sync or local
//! area, writes items into it as `chrome.storage.<area>.set` and `.remove` do (the extension's
//! `onChanged` fires), and learns which extensions changed their sync area, so that it carries
//! `chrome.storage.sync` between the account's devices as Chrome Sync does, and brings the data of
//! the extensions of Chrome on this computer. On stock CEF [`available`] is false and every call
//! here says it failed.
//!
//! Every call is made on CEF's UI thread, and every answer comes on it, later, while CEF runs its
//! work: an answer never comes during the call that asked for it.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::OnceLock,
};

use serde_json::{Map, Value};

use super::{EXTENSION_STORAGE, supports, symbol};

/// Which of an extension's storage areas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StorageArea {
    /// `chrome.storage.sync`: what Chrome Sync carries to the account's other devices.
    Sync,
    /// `chrome.storage.local`: this device's only.
    Local,
}

impl StorageArea {
    fn name(self) -> &'static CStr {
        match self {
            Self::Sync => c"sync",
            Self::Local => c"local",
        }
    }
}

/// An area's items, as the extension set them.
pub type Items = Map<String, Value>;

type Done = unsafe extern "C" fn(*mut c_void, *const c_char);

/// The functions of `sid_engine.h` that this module calls.
struct Api {
    read: unsafe extern "C" fn(
        c_int,
        *const c_char,
        *const c_char,
        Option<Done>,
        *mut c_void,
    ) -> c_int,
    write: unsafe extern "C" fn(
        c_int,
        *const c_char,
        *const c_char,
        *const c_char,
        *const c_char,
        Option<Done>,
        *mut c_void,
    ) -> c_int,
    changes: unsafe extern "C" fn(c_int) -> *mut c_char,
    serial: unsafe extern "C" fn() -> c_int,
    free: unsafe extern "C" fn(*mut c_char),
}

/// `SID_STORAGE_STARTED` in `sid_engine.h`.
const STARTED: c_int = 1;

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
    if !supports(EXTENSION_STORAGE) {
        return None;
    }
    API.get_or_init(|| {
        let read = symbol(c"sid_engine_extension_storage_read")?;
        let write = symbol(c"sid_engine_extension_storage_write")?;
        let changes = symbol(c"sid_engine_extension_storage_changes")?;
        let serial = symbol(c"sid_engine_extension_storage_serial")?;
        let free = symbol(c"sid_engine_free_string")?;
        // SAFETY: every name is that of an `extern "C"` function of `sid_engine.h`, declared there
        // with exactly these types; the engine reports `extension-storage` only if it carries them.
        unsafe {
            Some(Api {
                read: function(read),
                write: function(write),
                changes: function(changes),
                serial: function(serial),
                free: function(free),
            })
        }
    })
    .as_ref()
}

/// Whether this process's engine reaches extensions' storage: Sid's own build of CEF, revision 3.
pub fn available() -> bool {
    api().is_some()
}

/// What the engine calls back with: the boxed answer of one read or write.
type Answer = Box<dyn FnOnce(Option<String>)>;

/// The engine's `done`: hands the text (or its absence) to the answer the call boxed, once.
unsafe extern "C" fn finished(context: *mut c_void, json: *const c_char) {
    if context.is_null() {
        return;
    }
    // SAFETY: `context` is the `Box<Answer>` `start` leaked for this call, and the engine calls
    // `done` once per call it started.
    let answer = unsafe { Box::from_raw(context.cast::<Answer>()) };
    let text = (!json.is_null()).then(|| {
        // SAFETY: a NUL-terminated string the engine keeps alive during this call.
        unsafe { CStr::from_ptr(json) }
            .to_string_lossy()
            .into_owned()
    });
    // A panic must not cross into C++: it is caught and the answer is lost.
    let _ = catch_unwind(AssertUnwindSafe(move || answer(text)));
}

/// Leaks `answer` for the engine and takes it back when the engine did not start.
fn start(answer: Answer, call: impl FnOnce(Option<Done>, *mut c_void) -> c_int) -> bool {
    let context = Box::into_raw(Box::new(answer)).cast::<c_void>();
    if call(Some(finished), context) == STARTED {
        return true;
    }
    // SAFETY: the engine did not start, so it never calls `done`: the box is still ours.
    drop(unsafe { Box::from_raw(context.cast::<Answer>()) });
    false
}

/// Reads every item of the `area` of extension `id` in the profile of the page `browser_id`.
/// Returns false when the engine cannot (then `done` is never called); otherwise `done` gets the
/// items, or None when the read failed.
pub fn read(
    browser_id: i32,
    id: &str,
    area: StorageArea,
    done: impl FnOnce(Option<Items>) + 'static,
) -> bool {
    let Some(api) = api() else { return false };
    let Ok(id) = CString::new(id) else {
        return false;
    };
    let answer: Answer = Box::new(move |text| done(text.as_deref().and_then(parse_items)));
    start(answer, |callback, context| {
        // SAFETY: NUL-terminated strings that outlive the call; `context` is ours until `done`.
        unsafe {
            (api.read)(
                browser_id,
                id.as_ptr(),
                area.name().as_ptr(),
                callback,
                context,
            )
        }
    })
}

/// Sets `set` and then removes `remove` in the `area` of extension `id`, as the extension's own
/// `set` and `remove` would. Returns false when the engine cannot (then `done` is never called);
/// otherwise `done` says whether the write went through.
pub fn write(
    browser_id: i32,
    id: &str,
    area: StorageArea,
    set: &Items,
    remove: &[String],
    done: impl FnOnce(bool) + 'static,
) -> bool {
    let Some(api) = api() else { return false };
    let (Ok(id), Ok(set), Ok(remove)) = (
        CString::new(id),
        CString::new(Value::Object(set.clone()).to_string()),
        CString::new(Value::from(remove.to_vec()).to_string()),
    ) else {
        return false;
    };
    let answer: Answer = Box::new(move |text| done(text.is_some()));
    start(answer, |callback, context| {
        // SAFETY: NUL-terminated strings that outlive the call; `context` is ours until `done`.
        unsafe {
            (api.write)(
                browser_id,
                id.as_ptr(),
                area.name().as_ptr(),
                set.as_ptr(),
                remove.as_ptr(),
                callback,
                context,
            )
        }
    })
}

/// The extensions whose sync area changed in the profile of the page `browser_id` since the last
/// call for that profile; None on stock CEF or when the page is gone.
pub fn changed(browser_id: i32) -> Option<Vec<String>> {
    let api = api()?;
    // SAFETY: the UI thread rule is the caller's; the text is the engine's copy, freed below.
    let text = unsafe { (api.changes)(browser_id) };
    if text.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string the engine allocated.
    let owned = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the engine's own string, freed once by the engine's own function.
    unsafe { (api.free)(text) };
    parse_ids(&owned)
}

/// A number that goes up with every change [`changed`] lists, in any profile; 0 on stock CEF.
pub fn serial() -> i32 {
    // SAFETY: a function of no arguments; the UI thread rule is the caller's.
    api().map_or(0, |api| unsafe { (api.serial)() })
}

/// The items of `brought` whose keys `current` does not have.
pub fn missing_from(current: &Items, brought: Items) -> Items {
    brought
        .into_iter()
        .filter(|(key, _)| !current.contains_key(key))
        .collect()
}

/// An area's items from the engine's JSON object; None for anything else.
pub fn parse_items(text: &str) -> Option<Items> {
    match serde_json::from_str(text).ok()? {
        Value::Object(items) => Some(items),
        _ => None,
    }
}

/// Extension ids from the engine's JSON array; texts only.
fn parse_ids(text: &str) -> Option<Vec<String>> {
    let Value::Array(ids) = serde_json::from_str(text).ok()? else {
        return None;
    };
    Some(
        ids.into_iter()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        include_str!("../../../../packaging/cef-build/engine/include/sid_engine.h");

    #[test]
    fn the_header_declares_what_sid_calls_with_the_same_codes() {
        for declaration in [
            "SID_ENGINE_EXPORT int sid_engine_extension_storage_read(int browser_id, const char* extension_id, const char* area,",
            "SID_ENGINE_EXPORT int sid_engine_extension_storage_write(int browser_id, const char* extension_id, const char* area,",
            "SID_ENGINE_EXPORT char* sid_engine_extension_storage_changes(int browser_id);",
            "SID_ENGINE_EXPORT int sid_engine_extension_storage_serial(void);",
            "typedef void (*sid_engine_storage_done)(void* context, const char* json);",
        ] {
            assert!(HEADER.contains(declaration), "{declaration}");
        }
        let started = HEADER
            .lines()
            .find(|line| line.starts_with("#define SID_STORAGE_STARTED "))
            .and_then(|line| line.split_whitespace().nth(2))
            .and_then(|code| code.parse::<c_int>().ok());
        assert_eq!(started, Some(STARTED));
        let marker = include_str!(
            "../../../../packaging/cef-build/engine/src/common/cef/libcef/browser/sid/sid_engine_info.cc"
        );
        assert!(marker.contains(r#"\"extension-storage\""#));
        assert_eq!(StorageArea::Sync.name(), c"sync");
        assert_eq!(StorageArea::Local.name(), c"local");
    }

    #[test]
    fn items_and_ids_are_read_as_the_engine_writes_them() {
        let items = parse_items(r#"{"a":1,"b":{"c":[true]}}"#).unwrap();
        assert_eq!(items.get("a"), Some(&Value::from(1)));
        assert!(parse_items("[1]").is_none());
        assert!(parse_items("not json").is_none());
        assert_eq!(
            parse_ids(r#"["abc",3,"def"]"#),
            Some(vec!["abc".to_owned(), "def".to_owned()])
        );
        assert!(parse_ids("{}").is_none());
    }

    #[test]
    fn only_keys_the_area_lacks_are_brought_again() {
        let current = parse_items(r#"{"kept":"here","both":1}"#).unwrap();
        let brought = parse_items(r#"{"both":2,"new":[1]}"#).unwrap();
        let missing = missing_from(&current, brought);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing.get("new"), Some(&Value::from(vec![1])));
    }

    #[test]
    fn without_sids_engine_nothing_is_read_or_written() {
        // Unit tests run without CEF loaded, as on stock CEF.
        assert!(!available());
        assert!(!read(1, "id", StorageArea::Sync, |_| unreachable!()));
        assert!(!write(
            1,
            "id",
            StorageArea::Local,
            &Items::new(),
            &[],
            |_| unreachable!()
        ));
        assert_eq!(changed(1), None);
        assert_eq!(serial(), 0);
    }
}

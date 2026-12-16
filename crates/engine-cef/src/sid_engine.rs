//! What Sid's own build of CEF says about itself.
//!
//! Sid's engine patches (`packaging/cef-build/engine/`) add one exported C function to libcef,
//! `const char *sid_engine_info(void)`, which returns a static, NUL-terminated JSON text such as
//!
//! ```json
//! {"revision":1,"cef":"158.0.7","features":["fingerprint","extension-actions"]}
//! ```
//!
//! Stock CEF has no such symbol, so [`engine_info`] is `None` there and every feature that needs
//! the patched engine (the fingerprint protection of Settings > Privacy) stays off and says so.
//! Sid finds the function at run time instead of linking to it, so one Sid binary runs on both.
//!
//! Where it looks: macOS `dlopen(<framework>, RTLD_LAZY | RTLD_NOLOAD)` then `dlsym` on that
//! handle (CEF loads the framework by its path with `RTLD_LOCAL`; asking for that image by the
//! same path does not depend on how `RTLD_DEFAULT` treats a local image, and loads nothing if CEF
//! is not loaded yet); Linux `dlsym` over the global scope (libcef.so is linked into Sid);
//! Windows `GetModuleHandleA("libcef.dll")` and `GetProcAddress`.

pub mod actions;
pub mod install;
pub mod panels;
pub mod storage;
pub mod windows;

use std::sync::OnceLock;

use serde_json::Value;

/// The engine can blur and level what pages measure (`sid.identity`, canvas, WebGL, audio, cores,
/// fonts, voices, screen).
pub const FINGERPRINT: &str = "fingerprint";

/// The engine can report an extension button's badge, title and icon and press it as Chrome does
/// (see [`actions`]).
pub const EXTENSION_ACTIONS: &str = "extension-actions";

/// The engine can install an extension from the Chrome Web Store as Chrome Sync does (see
/// [`install`]).
pub const EXTENSION_INSTALL: &str = "extension-install";

/// The engine can read and write an extension's `chrome.storage` and say which extensions changed
/// their sync area (see [`storage`]).
pub const EXTENSION_STORAGE: &str = "extension-storage";

/// The engine hands Sid the side panels extensions ask for and runs their keyboard shortcuts (see
/// [`panels`]).
pub const EXTENSION_PANELS: &str = "extension-panels";

/// The engine shows extensions each window of Sid's as one normal window with its tabs (see
/// [`windows`]).
pub const EXTENSION_WINDOWS: &str = "extension-windows";

/// The longest text taken for an engine's description; a real one is a hundred bytes.
const MAX_INFO_BYTES: usize = 16 * 1024;

/// What the patched libcef reports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineInfo {
    /// The number of Sid's own changes to CEF, counted up with each one.
    pub revision: u32,
    /// The CEF version it is built from, as `158.0.7`.
    pub cef: String,
    /// What it can do, by name. A name Sid does not know is kept and does nothing.
    pub features: Vec<String>,
}

impl EngineInfo {
    pub fn has_feature(&self, name: &str) -> bool {
        self.features.iter().any(|feature| feature == name)
    }
}

/// Reads the text `sid_engine_info` returns. None when it is not a JSON object. The fields are
/// read the way the engine's side writes them and no stricter: a missing field is zero, empty or
/// none, a field of another kind is the same, and a feature that is not a text is left out.
pub fn parse_info(text: &str) -> Option<EngineInfo> {
    if text.len() > MAX_INFO_BYTES {
        return None;
    }
    let Value::Object(fields) = serde_json::from_str(text).ok()? else {
        return None;
    };
    Some(EngineInfo {
        revision: fields
            .get("revision")
            .and_then(Value::as_u64)
            .map_or(0, |revision| u32::try_from(revision).unwrap_or(u32::MAX)),
        cef: fields
            .get("cef")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        features: fields
            .get("features")
            .and_then(Value::as_array)
            .map(|features| {
                features
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// What this process's engine says about itself: Some on Sid's own build of CEF, None on stock
/// CEF (and before CEF is loaded; that is not remembered, so a later call can still find it).
pub fn engine_info() -> Option<&'static EngineInfo> {
    static INFO: OnceLock<Option<EngineInfo>> = OnceLock::new();
    resolve(&INFO, platform::lookup)
}

/// Whether the engine of this process has `feature`; false on stock CEF.
pub fn supports(feature: &str) -> bool {
    engine_info().is_some_and(|info| info.has_feature(feature))
}

/// The address of the engine's exported function `name`, or None where the engine does not have it
/// (stock CEF, or CEF not loaded yet). The caller says what the function is: see [`actions`].
pub(crate) fn symbol(name: &std::ffi::CStr) -> Option<*mut std::ffi::c_void> {
    platform::symbol(name)
}

/// How a look for the engine's description came out.
enum Lookup {
    /// CEF is not loaded (yet): nothing can be said, so nothing is remembered. (Linux links
    /// libcef.so in, so it never says this.)
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    NotLoaded,
    /// CEF is loaded and has no such function: stock CEF.
    Missing,
    /// The text the function returned.
    Found(String),
}

/// The remembered answer, once there is one: `look` runs again only while CEF is not loaded.
fn resolve(
    cell: &'static OnceLock<Option<EngineInfo>>,
    look: impl FnOnce() -> Lookup,
) -> Option<&'static EngineInfo> {
    if let Some(known) = cell.get() {
        return known.as_ref();
    }
    let found = match look() {
        Lookup::NotLoaded => return None,
        Lookup::Missing => None,
        Lookup::Found(text) => parse_info(&text),
    };
    cell.get_or_init(|| found).as_ref()
}

/// Calls `sid_engine_info` and copies its text.
///
/// # Safety
/// `symbol` must be the address of `const char *sid_engine_info(void)` of a library that stays
/// loaded.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
unsafe fn read_info(symbol: *mut std::ffi::c_void) -> Lookup {
    use std::ffi::{CStr, c_char, c_void};

    // SAFETY: the caller says `symbol` is that function, and a function address and a data
    // pointer are the same size on every system Sid runs on.
    let info = unsafe {
        std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *const c_char>(symbol)
    };
    // SAFETY: the function takes no argument and returns a static string or null.
    let text = unsafe { info() };
    if text.is_null() {
        return Lookup::Missing;
    }
    // SAFETY: not null, and a NUL-terminated string that is not freed (it is the function's own).
    match unsafe { CStr::from_ptr(text) }.to_str() {
        Ok(text) => Lookup::Found(text.to_owned()),
        Err(_) => Lookup::Missing,
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::{
        ffi::{CString, c_char, c_int, c_void},
        os::unix::ffi::OsStrExt as _,
    };

    use super::{Lookup, read_info};

    unsafe extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    const RTLD_LAZY: c_int = 0x1;
    const RTLD_NOLOAD: c_int = 0x10;

    /// The framework's path, written the way `host::macos::load_framework` finds it (from the
    /// executable, for the browser and for a helper) so that it names the image CEF loaded.
    fn framework_paths() -> Vec<std::path::PathBuf> {
        let Some(folder) = std::env::current_exe()
            .ok()
            .and_then(|executable| executable.parent().map(std::path::Path::to_path_buf))
        else {
            return Vec::new();
        };
        ["../Frameworks", "../../.."]
            .iter()
            .filter_map(|bundle| {
                folder
                    .join(bundle)
                    .join(cef::sys::FRAMEWORK_PATH)
                    .canonicalize()
                    .ok()
            })
            .collect()
    }

    pub(super) fn lookup() -> Lookup {
        for path in framework_paths() {
            let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
                continue;
            };
            // SAFETY: `path` is a NUL-terminated string that outlives the call. `RTLD_NOLOAD`
            // makes `dlopen` answer only for an image that is loaded already; it loads nothing.
            // The handle is kept for the life of the process (the image is never unloaded).
            let handle = unsafe { dlopen(path.as_ptr(), RTLD_LAZY | RTLD_NOLOAD) };
            if handle.is_null() {
                continue;
            }
            // SAFETY: `handle` is a live handle and the name is a NUL-terminated literal.
            let symbol = unsafe { dlsym(handle, c"sid_engine_info".as_ptr()) };
            if symbol.is_null() {
                return Lookup::Missing;
            }
            // SAFETY: the address is that of `sid_engine_info` in the loaded framework.
            return unsafe { read_info(symbol) };
        }
        Lookup::NotLoaded
    }

    /// The address of `name` in the loaded framework, found the way `lookup` finds the engine's
    /// description.
    pub(super) fn symbol(name: &std::ffi::CStr) -> Option<*mut c_void> {
        for path in framework_paths() {
            let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
                continue;
            };
            // SAFETY: as in `lookup`: `RTLD_NOLOAD` loads nothing, the handle lives as long as the
            // process, and `name` is a NUL-terminated string.
            let handle = unsafe { dlopen(path.as_ptr(), RTLD_LAZY | RTLD_NOLOAD) };
            if handle.is_null() {
                continue;
            }
            // SAFETY: `handle` is a live handle.
            let address = unsafe { dlsym(handle, name.as_ptr()) };
            return (!address.is_null()).then_some(address);
        }
        None
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::ffi::{c_char, c_void};

    use super::{Lookup, read_info};

    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    /// The global scope, where libcef.so is: it is linked into Sid, so it is always loaded.
    const RTLD_DEFAULT: *mut c_void = std::ptr::null_mut();

    pub(super) fn lookup() -> Lookup {
        // SAFETY: `RTLD_DEFAULT` is a valid handle and the name is a NUL-terminated literal.
        let symbol = unsafe { dlsym(RTLD_DEFAULT, c"sid_engine_info".as_ptr()) };
        if symbol.is_null() {
            return Lookup::Missing;
        }
        // SAFETY: the address is that of `sid_engine_info` in libcef.so, which stays loaded.
        unsafe { read_info(symbol) }
    }

    /// The address of `name` in the global scope, where libcef.so is.
    pub(super) fn symbol(name: &std::ffi::CStr) -> Option<*mut c_void> {
        // SAFETY: `RTLD_DEFAULT` is a valid handle and `name` is a NUL-terminated string.
        let address = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
        (!address.is_null()).then_some(address)
    }
}

// Not compiled on the machine that wrote it (the Windows build needs MSVC and CEF's Windows
// files); it is type-checked for `x86_64-pc-windows-msvc` on its own, and kept to the two
// calls Windows has for this.
#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::{c_char, c_void};

    use super::{Lookup, read_info};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    pub(super) fn lookup() -> Lookup {
        // SAFETY: the name is a NUL-terminated literal. This only asks for a module that is
        // loaded already, and does not count a reference to it.
        let module = unsafe { GetModuleHandleA(c"libcef.dll".as_ptr()) };
        if module.is_null() {
            return Lookup::NotLoaded;
        }
        // SAFETY: `module` is a loaded module and the name is a NUL-terminated literal.
        let symbol = unsafe { GetProcAddress(module, c"sid_engine_info".as_ptr()) };
        if symbol.is_null() {
            return Lookup::Missing;
        }
        // SAFETY: the address is that of `sid_engine_info` in libcef.dll, which stays loaded.
        unsafe { read_info(symbol) }
    }

    /// The address of `name` in libcef.dll, if it is loaded.
    pub(super) fn symbol(name: &std::ffi::CStr) -> Option<*mut c_void> {
        // SAFETY: the name is a NUL-terminated literal; this only asks for a module that is loaded.
        let module = unsafe { GetModuleHandleA(c"libcef.dll".as_ptr()) };
        if module.is_null() {
            return None;
        }
        // SAFETY: `module` is a loaded module and `name` is a NUL-terminated string.
        let address = unsafe { GetProcAddress(module, name.as_ptr()) };
        (!address.is_null()).then_some(address)
    }
}

/// Another system has no engine to ask.
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod platform {
    use super::Lookup;

    pub(super) fn lookup() -> Lookup {
        Lookup::Missing
    }

    pub(super) fn symbol(_name: &std::ffi::CStr) -> Option<*mut std::ffi::c_void> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const REAL: &str =
        r#"{"revision":1,"cef":"158.0.7","features":["fingerprint","extension-actions"]}"#;

    #[test]
    fn a_description_of_the_engine_is_read() {
        let info = parse_info(REAL).unwrap();
        assert_eq!(info.revision, 1);
        assert_eq!(info.cef, "158.0.7");
        assert_eq!(info.features, ["fingerprint", "extension-actions"]);
        assert!(info.has_feature(FINGERPRINT));
        assert!(info.has_feature("extension-actions"));
        assert!(!info.has_feature("Fingerprint"), "names are exact");
        assert!(!info.has_feature(""));
        assert!(!info.has_feature("finger"));
        // Spaces, a new line and fields of a later revision do not matter.
        let spaced = parse_info(
            "{ \"features\" : [ \"fingerprint\" ],\n \"later\": {\"x\": [1, 2]}, \"revision\": 7, \"cef\": \"160.1.2\" }\n",
        )
        .unwrap();
        assert_eq!((spaced.revision, spaced.cef.as_str()), (7, "160.1.2"));
        assert!(spaced.has_feature(FINGERPRINT));
    }

    #[test]
    fn a_field_that_is_missing_or_of_another_kind_is_zero_empty_or_none() {
        assert_eq!(parse_info("{}"), Some(EngineInfo::default()));
        let only_revision = parse_info(r#"{"revision":3}"#).unwrap();
        assert_eq!(only_revision.revision, 3);
        assert!(only_revision.cef.is_empty() && only_revision.features.is_empty());
        let only_features = parse_info(r#"{"features":["fingerprint"]}"#).unwrap();
        assert_eq!(only_features.revision, 0);
        assert!(only_features.has_feature(FINGERPRINT));
        let odd = parse_info(r#"{"revision":"2","cef":158,"features":"fingerprint"}"#).unwrap();
        assert_eq!(odd, EngineInfo::default());
        for revision in ["-1", "1.5", "null", "[]"] {
            let info = parse_info(&format!(r#"{{"revision":{revision}}}"#)).unwrap();
            assert_eq!(info.revision, 0, "{revision}");
        }
        assert_eq!(
            parse_info(r#"{"revision":99999999999}"#).unwrap().revision,
            u32::MAX
        );
        // A feature that is not a text is left out; the rest stay.
        let mixed =
            parse_info(r#"{"features":["fingerprint",7,null,["x"],{"a":1},"two"]}"#).unwrap();
        assert_eq!(mixed.features, ["fingerprint", "two"]);
    }

    #[test]
    fn features_with_names_sid_does_not_know_are_kept_and_do_nothing() {
        let info =
            parse_info(r#"{"revision":2,"features":["fingerprint","time-travel"]}"#).unwrap();
        assert!(info.has_feature("time-travel"));
        assert!(info.has_feature(FINGERPRINT));
        assert!(!info.has_feature("extension-actions"));
        let none = parse_info(r#"{"revision":2,"features":[]}"#).unwrap();
        assert!(!none.has_feature(FINGERPRINT));
    }

    #[test]
    fn what_is_not_a_json_object_is_not_an_engine() {
        for junk in [
            "",
            " ",
            "not json",
            "{",
            "{\"revision\":1",
            "[]",
            "[{\"revision\":1}]",
            "\"fingerprint\"",
            "42",
            "true",
            "null",
            "revision=1",
            "\u{0}",
        ] {
            assert_eq!(parse_info(junk), None, "{junk:?}");
        }
        let long = format!(r#"{{"cef":"{}"}}"#, "x".repeat(MAX_INFO_BYTES));
        assert_eq!(parse_info(&long), None);
    }

    #[test]
    fn nothing_is_remembered_until_cef_is_loaded_and_then_the_first_answer_stands() {
        static CELL: OnceLock<Option<EngineInfo>> = OnceLock::new();
        let looks = Cell::new(0);
        let look = |lookup: Lookup| {
            looks.set(looks.get() + 1);
            lookup
        };
        // Asked before CEF is loaded, any number of times: no answer, and no answer kept.
        assert!(resolve(&CELL, || look(Lookup::NotLoaded)).is_none());
        assert!(resolve(&CELL, || look(Lookup::NotLoaded)).is_none());
        assert!(CELL.get().is_none());
        assert_eq!(looks.get(), 2);
        // Once it is, the answer is found and kept; the lookup is not made again.
        let info = resolve(&CELL, || look(Lookup::Found(REAL.to_owned()))).unwrap();
        assert!(info.has_feature(FINGERPRINT));
        assert_eq!(looks.get(), 3);
        let again = resolve(&CELL, || look(Lookup::Missing)).unwrap();
        assert!(std::ptr::eq(info, again));
        assert_eq!(looks.get(), 3);
    }

    #[test]
    fn stock_cef_and_a_description_that_cannot_be_read_both_mean_no_engine_and_are_kept() {
        static STOCK: OnceLock<Option<EngineInfo>> = OnceLock::new();
        assert!(resolve(&STOCK, || Lookup::Missing).is_none());
        assert!(STOCK.get().is_some(), "the answer is kept");
        assert!(resolve(&STOCK, || panic!("asked again")).is_none());

        static JUNK: OnceLock<Option<EngineInfo>> = OnceLock::new();
        assert!(resolve(&JUNK, || Lookup::Found("not json".into())).is_none());
        assert!(resolve(&JUNK, || panic!("asked again")).is_none());
    }

    #[test]
    fn this_machine_runs_stock_cef() {
        // A test binary is not an app bundle with Sid's framework: nothing to find.
        assert!(engine_info().is_none());
        assert!(!supports(FINGERPRINT));
        assert!(!supports(""));
    }
}

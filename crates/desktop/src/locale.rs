//! Sid's own words in the person's language: English, or Korean when Settings > Languages or
//! the system asks for it. The language is chosen once at launch, so the app's menus, the
//! context menus and the bars agree; settings pages are still in English.

mod ko;

use std::{borrow::Cow, sync::OnceLock};

use browser_core::UiLanguage;

static KOREAN: OnceLock<bool> = OnceLock::new();

/// Chooses the language at launch, before the menus are made.
pub(crate) fn init(language: UiLanguage) {
    let _ = KOREAN.set(language.is_korean(system_language().as_deref()));
}

/// Whether Sid's screens are in Korean, for sentences built with names in them.
pub(crate) fn is_korean() -> bool {
    KOREAN.get().copied().unwrap_or(false)
}

/// `english` in the language of Sid's screens.
pub(crate) fn t(english: &'static str) -> &'static str {
    if is_korean() {
        ko::word(english).unwrap_or(english)
    } else {
        english
    }
}

/// A menu item's title in the language of Sid's screens; titles with a count or a name in
/// them follow their pattern.
pub(crate) fn menu_title(title: Cow<'static, str>) -> Cow<'static, str> {
    if !is_korean() {
        return title;
    }
    match title {
        Cow::Borrowed(english) => Cow::Borrowed(t(english)),
        Cow::Owned(english) => Cow::Owned(ko::sentence(&english).unwrap_or(english)),
    }
}

#[cfg(target_os = "macos")]
fn system_language() -> Option<String> {
    use cocoa::base::{id, nil};
    use objc::{class, msg_send, sel, sel_impl};

    // SAFETY: NSLocale's class method returns an autoreleased array of NSStrings, read here
    // on the main thread before the app starts.
    unsafe {
        let languages: id = msg_send![class!(NSLocale), preferredLanguages];
        if languages == nil {
            return None;
        }
        let count: usize = msg_send![languages, count];
        if count == 0 {
            return None;
        }
        let first: id = msg_send![languages, objectAtIndex: 0usize];
        let text: *const std::os::raw::c_char = msg_send![first, UTF8String];
        (!text.is_null()).then(|| {
            std::ffi::CStr::from_ptr(text)
                .to_string_lossy()
                .into_owned()
        })
    }
}

#[cfg(not(target_os = "macos"))]
fn system_language() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
}

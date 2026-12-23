//! Sid's own words in the person's language: English, or Korean when Settings > Languages or
//! the system asks for it. The language is chosen once at launch, so the app's menus, the
//! context menus, the bars and the settings pages agree.
//!
//! Sid's words are written in English in the source. `t` gives one in the language of the screens,
//! `phrase` a sentence with parts in it, and `menu_title` a menu's title. Names, addresses and
//! what a person or a site wrote are never passed through any of them.

#[cfg(test)]
mod coverage;
mod ko;
mod scripts;
#[cfg(test)]
pub(crate) mod testing;

use std::{borrow::Cow, fmt::Display, sync::OnceLock};

use browser_core::UiLanguage;

static KOREAN: OnceLock<bool> = OnceLock::new();

/// Chooses the language at launch, before the menus are made.
pub(crate) fn init(language: UiLanguage) {
    let _ = KOREAN.set(language.is_korean(system_language().as_deref()));
}

/// Whether Sid's screens are in Korean, for sentences built with names in them.
pub(crate) fn is_korean() -> bool {
    #[cfg(test)]
    if let Some(forced) = testing::FORCED.with(std::cell::Cell::get) {
        return forced;
    }
    KOREAN.get().copied().unwrap_or(false)
}

/// The language of a page's text, as HTML names it.
pub(crate) fn html_lang() -> &'static str {
    if is_korean() { "ko" } else { "en" }
}

/// `english` in the language of Sid's screens.
pub(crate) fn t(english: &'static str) -> &'static str {
    if !is_korean() {
        return english;
    }
    match ko::word(english) {
        Some(korean) => korean,
        None => {
            #[cfg(test)]
            testing::missing(english);
            english
        }
    }
}

/// A text of Sid's as its screens have it in each of their languages: to know it again in what was
/// kept, whichever they were in then.
pub(crate) fn in_each(english: &'static str) -> [&'static str; 2] {
    [english, ko::word(english).unwrap_or(english)]
}

/// `english` in the language of Sid's screens where the same English word is another word of
/// Korean in another place: the Korean is looked up as `"context|english"`.
pub(crate) fn t_in(context: &'static str, english: &'static str) -> &'static str {
    if is_korean() {
        ko::word(&format!("{context}|{english}")).unwrap_or(english)
    } else {
        english
    }
}

/// A message of Sid's, already made as a sentence (a status line of Settings), in the language of
/// Sid's screens: a sentence Sid knows, or one of its patterns with a name or a path in it; any
/// other text stays as it is.
pub(crate) fn message(english: String) -> String {
    if !is_korean() {
        return english;
    }
    ko::word(&english)
        .map(str::to_owned)
        .or_else(|| ko::message(&english))
        .unwrap_or(english)
}

/// A script of the Settings pages, with the texts it writes into its page in the language of
/// Sid's screens.
pub(crate) fn script(source: &'static str) -> Cow<'static, str> {
    if is_korean() {
        Cow::Owned(scripts::translate(source, ko::script_words()))
    } else {
        Cow::Borrowed(source)
    }
}

/// Words to find a Settings page by in Korean, beside the English ones its entry has.
pub(crate) fn search_terms(page: &str) -> Option<&'static str> {
    if is_korean() {
        ko::search_terms(page)
    } else {
        None
    }
}

/// A sentence with parts in it, in the language of Sid's screens. `template` is the English
/// sentence with `{}` where the next part goes (`{0}`, `{1}` for a part by its place, when the
/// parts change places in the other language); it is also what the Korean is looked up by.
pub(crate) fn phrase(template: &'static str, parts: &[&dyn Display]) -> String {
    use std::fmt::Write as _;

    let template = t(template);
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0;
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(length) = rest[open..].find('}') else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let name = &rest[open + 1..open + length];
        let index = if name.is_empty() {
            next += 1;
            Some(next - 1)
        } else {
            name.parse::<usize>().ok()
        };
        match index.and_then(|index| parts.get(index)) {
            Some(part) => {
                let _ = write!(out, "{part}");
            }
            None => out.push_str(&rest[open..=open + length]),
        }
        rest = &rest[open + length + 1..];
    }
    out.push_str(rest);
    out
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
        .or_else(display_language)
}

/// The language Windows shows itself in: it names none in the environment.
#[cfg(target_os = "windows")]
fn display_language() -> Option<String> {
    platform_windows::preferences::ui_language().ok().flatten()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn display_language() -> Option<String> {
    None
}

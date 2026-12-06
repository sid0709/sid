//! A profile's extensions as Chromium keeps them in its preferences: the list, and which are
//! pinned to the toolbar. CEF has no extension interface (no `cef_extension*.h` in 156 or 158), so
//! the preferences are all there is to read, and the one thing written is the pinned list, which
//! Chromium's toolbar model watches.

use cef::{
    CefString, CefStringList, ImplDictionaryValue as _, ImplListValue as _,
    ImplPreferenceManager as _, ImplRequestContext as _, ImplValue as _, RequestContext, Value,
    ValueType, list_value_create, value_create,
};
use serde_json::Value as Json;

use super::records::{self, Disk};

/// What Chromium keeps for every extension.
const SETTINGS: &str = "extensions.settings";
/// The extensions pinned to the toolbar, in order.
const PINNED: &str = "extensions.pinned_extensions";

/// The extensions of the profile `context` belongs to, by name.
pub(crate) fn installed(context: &RequestContext) -> Vec<crate::Extension> {
    let Some(settings) = preference(context, SETTINGS) else {
        return Vec::new();
    };
    let pinned = pinned(context);
    records::from_settings(&settings, &pinned, &roots(context), &Disk)
        .into_iter()
        .map(crate::Extension::from)
        .collect()
}

/// The ids of the pinned extensions, in the order of the toolbar.
pub(crate) fn pinned(context: &RequestContext) -> Vec<String> {
    preference(context, PINNED)
        .and_then(|value| {
            Some(
                value
                    .as_array()?
                    .iter()
                    .filter_map(|id| id.as_str())
                    .filter(|id| records::is_extension_id(id))
                    .map(str::to_owned)
                    .collect(),
            )
        })
        .unwrap_or_default()
}

/// Pins an extension to the toolbar, at the end, or takes it off. False when Chromium would not
/// take the preference (the profile is not ready, or the id is not an extension's).
pub(crate) fn set_pinned(context: &RequestContext, id: &str, pin: bool) -> bool {
    if !records::is_extension_id(id) {
        return false;
    }
    let mut ids = pinned(context);
    let next = with_pin(&mut ids, id, pin);
    if !next {
        return true;
    }
    let Some(list) = list_value_create() else {
        return false;
    };
    list.set_size(ids.len());
    for (index, id) in ids.iter().enumerate() {
        list.set_string(index, Some(&CefString::from(id.as_str())));
    }
    let key = CefString::from(PINNED);
    if context.can_set_preference(Some(&key)) == 0 {
        return false;
    }
    let Some(mut value) = value_create() else {
        return false;
    };
    value.set_list(Some(&mut list.clone()));
    // CEF needs somewhere to put its reason: given nowhere, it changes nothing at all.
    let mut reason = CefString::from("");
    context.set_preference(Some(&key), Some(&mut value), Some(&mut reason)) != 0
}

/// Puts `id` in the list of pinned ids, or takes it out. Whether the list changed.
pub(crate) fn with_pin(ids: &mut Vec<String>, id: &str, pin: bool) -> bool {
    let at = ids.iter().position(|pinned| pinned == id);
    match (pin, at) {
        (true, None) => {
            ids.push(id.to_owned());
            true
        }
        (false, Some(at)) => {
            ids.remove(at);
            true
        }
        _ => false,
    }
}

/// Where the profile's extensions are installed: under its folder, either directly or in the
/// `Default` profile of that folder.
fn roots(context: &RequestContext) -> Vec<std::path::PathBuf> {
    let path = text(context.cache_path());
    if path.is_empty() {
        return Vec::new();
    }
    let base = std::path::PathBuf::from(path);
    vec![
        base.join("Extensions"),
        base.join("Default").join("Extensions"),
    ]
}

fn preference(context: &RequestContext, name: &str) -> Option<Json> {
    context
        .preference(Some(&CefString::from(name)))
        .map(|value| json(&value))
}

fn text(value: cef::CefStringUserfree) -> String {
    CefString::from(&value).to_string()
}

/// A preference's value as JSON, so that reading it is the same code as the tests' made-up ones.
fn json(value: &Value) -> Json {
    match value.get_type() {
        ValueType::BOOL => Json::Bool(value.bool() != 0),
        ValueType::INT => Json::from(value.int()),
        ValueType::DOUBLE => Json::from(value.double()),
        ValueType::STRING => Json::String(text(value.string())),
        ValueType::DICTIONARY => {
            let mut map = serde_json::Map::new();
            if let Some(dictionary) = value.dictionary() {
                let mut keys = CefStringList::new();
                dictionary.keys(Some(&mut keys));
                for key in keys {
                    if let Some(entry) = dictionary.value(Some(&CefString::from(key.as_str()))) {
                        map.insert(key, json(&entry));
                    }
                }
            }
            Json::Object(map)
        }
        ValueType::LIST => Json::Array(
            value
                .list()
                .map(|list| {
                    (0..list.size())
                        .filter_map(|index| list.value(index))
                        .map(|entry| json(&entry))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        _ => Json::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::with_pin;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn pinning_adds_at_the_end_once_and_unpinning_removes() {
        let mut pinned = ids(&["a", "b"]);
        assert!(with_pin(&mut pinned, "c", true));
        assert_eq!(pinned, ["a", "b", "c"]);
        assert!(!with_pin(&mut pinned, "c", true), "already pinned");
        assert!(with_pin(&mut pinned, "a", false));
        assert_eq!(pinned, ["b", "c"]);
        assert!(!with_pin(&mut pinned, "a", false), "not pinned");
        assert_eq!(pinned, ["b", "c"]);
    }
}

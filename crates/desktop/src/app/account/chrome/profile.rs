//! Which of Chrome's profiles is brought: the one signed in to the same Google account as Sid,
//! else the one Chrome used last, else `Default`, else the first.

use serde_json::Value;

/// The folder name of the profile to bring, from Chrome's `Local State`. `exists` says whether a
/// folder of that name is there.
pub(super) fn choose(
    state: &Value,
    email: Option<&str>,
    exists: impl Fn(&str) -> bool,
) -> Option<String> {
    let usable = |folder: &str| plain(folder) && exists(folder);
    let mut folders: Vec<(&String, &Value)> = state["profile"]["info_cache"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(folder, _)| usable(folder))
        .collect();
    folders.sort_by_key(|(folder, _)| *folder);
    let email = email.map(str::trim).filter(|email| !email.is_empty());
    if let Some(email) = email
        && let Some((folder, _)) = folders.iter().find(|(_, info)| {
            info["user_name"]
                .as_str()
                .is_some_and(|name| name.trim().eq_ignore_ascii_case(email))
        })
    {
        return Some((*folder).clone());
    }
    if let Some(last) = state["profile"]["last_used"].as_str().filter(|last| usable(last)) {
        return Some(last.to_owned());
    }
    if usable("Default") {
        return Some("Default".into());
    }
    folders.first().map(|(folder, _)| (*folder).clone())
}

/// A folder name of Chrome's own (`Default`, `Profile 3`), never a path.
fn plain(folder: &str) -> bool {
    !folder.is_empty()
        && folder != "."
        && folder != ".."
        && !folder.contains(['/', '\\', '\0'])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state() -> Value {
        json!({ "profile": {
            "last_used": "Profile 2",
            "info_cache": {
                "Default": { "name": "Person 1", "user_name": "" },
                "Profile 2": { "name": "Work", "user_name": "work@example.org" },
                "Profile 3": { "name": "Home", "user_name": "Home@Example.org" },
                "../escape": { "name": "Bad", "user_name": "bad@example.org" }
            }
        }})
    }

    #[test]
    fn the_profile_of_the_same_google_account_is_brought() {
        let all = |_: &str| true;
        assert_eq!(
            choose(&state(), Some("home@example.org"), all).as_deref(),
            Some("Profile 3")
        );
        // Another account, or none: the one Chrome used last.
        assert_eq!(
            choose(&state(), Some("else@example.org"), all).as_deref(),
            Some("Profile 2")
        );
        assert_eq!(choose(&state(), None, all).as_deref(), Some("Profile 2"));
        // A folder name that is a path is never used.
        assert_eq!(choose(&state(), Some("bad@example.org"), all).as_deref(), Some("Profile 2"));
    }

    #[test]
    fn missing_folders_fall_back_to_default_then_the_first() {
        let only = |names: &'static [&'static str]| move |name: &str| names.contains(&name);
        assert_eq!(
            choose(&state(), Some("work@example.org"), only(&["Default"])).as_deref(),
            Some("Default")
        );
        assert_eq!(
            choose(&state(), None, only(&["Profile 3"])).as_deref(),
            Some("Profile 3")
        );
        // A Chrome that never wrote Local State still has its Default profile.
        assert_eq!(
            choose(&Value::Null, None, only(&["Default"])).as_deref(),
            Some("Default")
        );
        assert_eq!(choose(&state(), None, only(&[])), None);
    }
}

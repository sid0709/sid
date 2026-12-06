//! What an extension's permissions let it do, in plain words, as Chrome says them on its
//! "Add extension" prompt. A permission Chrome does not mention (a quiet one such as `storage` or
//! `alarms`) says nothing here either; one this table does not know is shown as its own name, so
//! that nothing an extension may do is left out.

/// `(permission, what it lets the extension do)`. An empty text is a permission Chrome does not
/// warn about.
const TEXTS: &[(&str, &str)] = &[
    (
        "activeTab",
        "Use the page you are on when you press its button",
    ),
    ("alarms", ""),
    ("background", ""),
    ("bookmarks", "Read and change your bookmarks"),
    ("browsingData", "Delete your browsing data"),
    ("clipboardRead", "Read what you copy"),
    ("clipboardWrite", "Change what you copy"),
    (
        "contentSettings",
        "Change what sites may do, such as show pop-ups",
    ),
    ("contextMenus", ""),
    ("cookies", "Read and change your cookies"),
    (
        "debugger",
        "Read and change anything on the pages you visit",
    ),
    ("declarativeNetRequest", "Block content on pages"),
    (
        "declarativeNetRequestFeedback",
        "See which pages it blocked content on",
    ),
    (
        "declarativeNetRequestWithHostAccess",
        "Block content on the sites it can reach",
    ),
    ("downloads", "Manage your downloads"),
    ("downloads.open", "Open the files you downloaded"),
    ("favicon", "Read the icons of the sites you visit"),
    ("fontSettings", ""),
    ("geolocation", "Know where you are"),
    ("history", "Read and change your browsing history"),
    ("identity", "Know the account you sign in with"),
    ("idle", ""),
    ("management", "Manage your other extensions"),
    ("nativeMessaging", "Talk to other programs on this computer"),
    ("notifications", "Show notifications"),
    ("offscreen", ""),
    ("pageCapture", "Save pages you visit"),
    ("power", ""),
    ("privacy", "Change your privacy settings"),
    ("proxy", "Control how Sid connects to the internet"),
    ("scripting", ""),
    ("search", ""),
    ("sessions", "Read the tabs you closed lately"),
    ("sidePanel", "Show a panel beside the page"),
    ("storage", ""),
    ("system.cpu", "Read your computer's processor use"),
    ("system.display", "Read your displays' details"),
    ("system.memory", "Read your computer's memory use"),
    ("system.storage", "Read your disks' details"),
    ("tabCapture", "Capture the page you are on"),
    ("tabGroups", "Manage your tab groups"),
    (
        "tabs",
        "See the address and title of the pages you have open",
    ),
    ("topSites", "See the sites you visit most"),
    ("unlimitedStorage", ""),
    ("webNavigation", "See the pages you visit"),
    ("webRequest", "See the requests pages make"),
    (
        "webRequestAuthProvider",
        "Answer a site's request to sign in",
    ),
    (
        "webRequestBlocking",
        "Block or change the requests pages make",
    ),
];

/// Every sentence this table can say, for the Korean of each (`locale/ko/settings/extensions.rs`).
pub fn texts() -> Vec<&'static str> {
    TEXTS
        .iter()
        .map(|(_, text)| *text)
        .filter(|text| !text.is_empty())
        .collect()
}

/// The words for each of `permissions`, each once, in the order Sid lists them: what an
/// extension may do about your data first. A permission the table has no word for is its own
/// name.
pub(crate) fn describe(permissions: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    for permission in permissions {
        let text = match TEXTS.iter().find(|(name, _)| name == permission) {
            Some((_, "")) => continue,
            Some((_, text)) => (*text).to_owned(),
            // A permission that is not known is shown as it is named, so it is not left out.
            None => permission.clone(),
        };
        if !seen.contains(&text) {
            seen.push(text);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn quiet_permissions_say_nothing_and_known_ones_say_what_they_allow() {
        let texts = describe(&list(&["storage", "alarms", "tabs", "history", "tabs"]));
        assert_eq!(
            texts,
            [
                "See the address and title of the pages you have open",
                "Read and change your browsing history"
            ]
        );
    }

    #[test]
    fn a_permission_without_a_word_is_shown_by_its_name() {
        assert_eq!(describe(&list(&["somethingNew"])), ["somethingNew"]);
    }

    #[test]
    fn the_table_names_each_permission_once() {
        let mut names: Vec<_> = TEXTS.iter().map(|(name, _)| *name).collect();
        let before = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(before, names.len());
    }
}

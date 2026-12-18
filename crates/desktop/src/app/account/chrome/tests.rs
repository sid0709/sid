use std::fs;

use serde_json::json;

use super::*;

const EXTENSION: &str = "cjpalhdlnbpafiamejdnhcphjbkeiagm";

fn chrome(root: &Path) {
    fs::write(
        root.join("Local State"),
        json!({ "profile": {
            "last_used": "Default",
            "info_cache": {
                "Default": { "name": "Person 1", "user_name": "" },
                "Profile 1": { "name": "Me", "user_name": "me@example.org" }
            }
        }})
        .to_string(),
    )
    .unwrap();
    let mine = root.join("Profile 1");
    fs::create_dir_all(&mine).unwrap();
    fs::create_dir_all(root.join("Default")).unwrap();
    let bookmarks = |name: &str, url: &str| {
        json!({ "roots": {
            "bookmark_bar": { "type": "folder", "children": [
                { "type": "url", "name": name, "url": url }
            ]},
            "other": { "type": "folder", "children": [] }
        }})
        .to_string()
    };
    fs::write(mine.join("Bookmarks"), bookmarks("Mail", "https://mail.example/")).unwrap();
    fs::write(
        mine.join("Account Bookmarks"),
        bookmarks("Board", "https://board.example/"),
    )
    .unwrap();
    fs::write(
        mine.join("AccountBookmarks"),
        bookmarks("Notes", "https://notes.example/"),
    )
    .unwrap();
    fs::write(
        mine.join("Secure Preferences"),
        json!({ "extensions": { "settings": {
            EXTENSION: { "location": 1, "from_webstore": true }
        }}})
        .to_string(),
    )
    .unwrap();
    fs::write(
        root.join("Default/Bookmarks"),
        bookmarks("Other", "https://other.example/"),
    )
    .unwrap();
}

fn urls(bookmarks: &[Bookmark]) -> Vec<String> {
    bookmarks
        .iter()
        .flat_map(browser_core::bookmark_tree::all_pages)
        .map(|page| page.url)
        .collect()
}

#[test]
fn the_chrome_profile_of_the_google_account_is_read() {
    let root = tempfile::tempdir().unwrap();
    chrome(root.path());
    let brought = read_from(root.path(), Some("ME@example.org"), None).unwrap();
    assert!(brought.errors.is_empty(), "{:?}", brought.errors);
    assert_eq!(
        urls(&brought.bookmarks),
        [
            "https://mail.example/",
            "https://notes.example/",
            "https://board.example/"
        ]
    );
    let ids: Vec<_> = brought.extensions.iter().map(|found| found.id.as_str()).collect();
    assert_eq!(ids, [EXTENSION]);
    // The made-up profile has no History or Login Data, and no passwords were asked for.
    assert!(brought.logins.is_empty() && brought.history.is_empty());

    // Signed in with another account: the profile Chrome used last.
    let other = read_from(root.path(), Some("else@example.org"), None).unwrap();
    assert_eq!(urls(&other.bookmarks), ["https://other.example/"]);
    assert!(other.extensions.is_empty());
}

#[test]
fn no_chrome_brings_nothing() {
    let root = tempfile::tempdir().unwrap();
    assert!(read_from(&root.path().join("missing"), None, None).is_none());
}

#[cfg(unix)]
#[test]
fn a_chrome_folder_that_may_not_be_opened_is_blocked_not_missing() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Chrome");
    fs::create_dir_all(root.join("Default")).unwrap();
    assert!(!blocked(&root));
    assert!(!blocked(&temp.path().join("none")));
    fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads every folder: there the check has nothing to show.
    let refused = fs::read_dir(&root).is_err();
    let was = blocked(&root);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(was, refused);
}

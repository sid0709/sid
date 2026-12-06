use super::builtin_pages;

pub(super) fn path(host: &str, old_path: &str) -> Option<String> {
    let section = match host {
        "settings" | "newtab" | "page-source" | "page-qr" => return None,
        "history" => "history",
        "bookmarks" => "bookmarks",
        "collections" => "collections",
        "annotations" | "highlights" => "annotations",
        "downloads" | "download-internals" => return Some("downloads/history".into()),
        "extensions" | "extensions-internals" | "plugins" => return Some("extensions".into()),
        "password-manager" => return Some("sign-in".into()),
        "flags" => return Some("performance".into()),
        "help" => "help",
        "profile-picker" => "profiles",
        "about" | "version" | "versions" | "chrome-urls" | "sid-urls" => {
            return Some("help".into());
        }
        "credits" => "help/credits",
        "system" => "system/information",
        "untrusted" => "system/untrusted",
        "traces-internals" => "system/traces",
        "omnibox" => "system/omnibox-internals",
        "legion-internals" => "system/private-ai-internals",
        host if builtin_pages().iter().any(|page| page.host == host) => {
            return Some(with_suffix(&format!("system/{host}"), old_path));
        }
        _ => return None,
    };
    Some(with_suffix(section, old_path))
}

fn with_suffix(section: &str, old_path: &str) -> String {
    if old_path.is_empty() {
        section.into()
    } else {
        format!("{section}/{old_path}")
    }
}

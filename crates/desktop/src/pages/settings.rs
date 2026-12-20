//! What `sid://settings/…` answers with. Settings is drawn in GPUI over the tab that shows it
//! (`viewport::native_settings`), so the page the engine holds behind it shows nothing a person
//! reads: it has the title the tab carries. Two of its addresses ask the engine what only a page
//! can (`probe.rs`). Settings is not drawn beside another page in a split view, where the page
//! says so; an address that is none of Settings' says that.

use browser_core::InternalUrl;

use super::{frame, frame::esc};
use crate::{locale::t, viewport::native_settings::Shown};

pub(super) fn page(url: &InternalUrl, light: bool) -> (String, i32) {
    // The page behind Graphics and Media codecs asks the engine and shows nothing.
    if url.host == "settings"
        && let Some(kind) = super::probe::Kind::of(&url.path)
    {
        return (kind.page(light), 200);
    }
    if Shown::of_url(url).is_none() {
        let body = format!(
            r#"<h1>{}</h1><p><a href="sid://settings">{}</a></p>"#,
            esc(t("Page unavailable")),
            esc(t("Open Settings")),
        );
        return (frame::document(light, t("Settings"), &body), 404);
    }
    let body = format!(
        "<h1>{}</h1><p>{}</p>",
        esc(t("Settings")),
        esc(t(
            "Settings can’t be shown beside another page. Close the split view to use it."
        )),
    );
    (frame::document(light, title(url), &body), 200)
}

/// What the tab of a page of Settings is called: the library's pages by their own names, the rest
/// Settings.
fn title(url: &InternalUrl) -> &'static str {
    match (url.path.split('/').next(), url.path.as_str()) {
        (Some("extensions"), _) => t("Extensions"),
        (Some("bookmarks"), _) => t("Bookmarks"),
        (Some("collections"), _) => t("Collections"),
        (Some("annotations"), _) => t("Highlights"),
        (Some("history"), _) => t("History"),
        (Some("downloads"), "downloads/history") => t("Downloads"),
        _ => t("Settings"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(path: &str) -> InternalUrl {
        InternalUrl {
            host: "settings".into(),
            path: path.into(),
            query: String::new(),
            fragment: String::new(),
        }
    }

    fn answer(path: &str) -> (String, i32) {
        page(&url(path), true)
    }

    #[test]
    fn the_tab_of_a_library_page_is_called_by_its_name_and_the_rest_settings() {
        let title = |path: &str| {
            let (html, _) = answer(path);
            let start = html.find("<title>").unwrap() + "<title>".len();
            html[start..html.find("</title>").unwrap()].to_owned()
        };
        assert_eq!(title("history"), "History");
        assert_eq!(title("history/clear"), "History");
        assert_eq!(title("bookmarks"), "Bookmarks");
        assert_eq!(title("collections"), "Collections");
        assert_eq!(title("annotations"), "Highlights");
        assert_eq!(title("extensions"), "Extensions");
        assert_eq!(title("downloads/history"), "Downloads");
        assert_eq!(title("downloads"), "Settings");
        assert_eq!(title("privacy"), "Settings");
        assert_eq!(title("system/tasks"), "Settings");
        assert_eq!(title(""), "Settings");
    }

    #[test]
    fn a_page_that_is_none_of_settings_says_so() {
        let (html, status) = answer("not-a-page");
        assert_eq!(status, 404);
        assert!(html.contains("Page unavailable") && html.contains("sid://settings"));
        let other = InternalUrl {
            host: "elsewhere".into(),
            ..url("privacy")
        };
        assert_eq!(page(&other, true).1, 404);
        // An address that changes a setting is no page to show.
        assert_eq!(answer("apply/theme").1, 404);
    }

    #[test]
    fn the_pages_drawn_in_gpui_are_blank_but_for_what_a_split_view_shows() {
        for path in [
            "",
            "agent",
            "privacy",
            "system",
            "system/tasks",
            "downloads/history",
        ] {
            let (html, status) = answer(path);
            assert_eq!(status, 200, "{path}");
            assert!(!html.contains("<script"), "{path}");
            assert!(html.contains("split view"), "{path}");
        }
    }

    #[test]
    fn the_pages_that_ask_the_engine_are_the_probes() {
        for path in ["system/gpu", "system/codecs"] {
            let (html, status) = answer(path);
            assert_eq!(status, 200);
            assert!(html.contains("<script"), "{path}");
        }
    }

    #[test]
    fn what_a_split_view_shows_is_told_in_korean() {
        let (_, missing) = crate::locale::testing::drawn_in(true, || answer("privacy"));
        assert!(missing.is_empty(), "{missing:?}");
    }
}

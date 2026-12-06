//! Korean for the tab menu's titles that carry a number: what the menu says when several tabs are
//! picked. The words Chrome, Edge and Whale use for their tabs: 탭, 새 창, 고정, 복제.

/// The Korean for a title of the menu of several picked tabs, by its English pattern, such as
/// `Move 3 Tabs to New Window`.
pub(super) fn sentence(english: &str) -> Option<String> {
    for (start, end, korean) in [
        ("Move ", " Tabs to New Window", "탭 {}개를 새 창으로 이동"),
        ("Reload ", " Tabs", "탭 {}개 새로고침"),
        ("Duplicate ", " Tabs", "탭 {}개 복제"),
        ("Pin ", " Tabs", "탭 {}개 고정"),
        ("Unpin ", " Tabs", "탭 {}개 고정 해제"),
        ("Bookmark ", " Tabs…", "탭 {}개 북마크…"),
    ] {
        if let Some(count) = english
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(end))
            .filter(|count| !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Some(korean.replace("{}", count));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::sentence;

    #[test]
    fn the_titles_of_the_menu_of_several_tabs_have_their_korean() {
        for (english, korean) in [
            ("Move 3 Tabs to New Window", "탭 3개를 새 창으로 이동"),
            ("Reload 12 Tabs", "탭 12개 새로고침"),
            ("Duplicate 2 Tabs", "탭 2개 복제"),
            ("Pin 4 Tabs", "탭 4개 고정"),
            ("Unpin 4 Tabs", "탭 4개 고정 해제"),
            ("Bookmark 5 Tabs…", "탭 5개 북마크…"),
        ] {
            assert_eq!(sentence(english).as_deref(), Some(korean), "{english}");
        }
    }

    #[test]
    fn a_title_that_is_not_one_of_them_has_none() {
        for english in [
            "Pin Tab",
            "Pin  Tabs",
            "Pin x Tabs",
            "Pinned 3 Tabs",
            "Reload",
        ] {
            assert_eq!(sentence(english), None, "{english}");
        }
    }
}

//! Chrome on this computer, brought along when sync turns on, and the extensions to install.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Brought from Chrome: {} bookmarks, {} history entries, {} extensions and {} passwords." => {
            "Chrome에서 가져옴: 북마크 {}개, 방문 기록 {}개, 확장 프로그램 {}개, 비밀번호 {}개."
        }
        _ => return None,
    })
}

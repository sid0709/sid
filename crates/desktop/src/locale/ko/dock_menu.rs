//! Korean for the Dock's menu of Sid's icon: what a window is beside its title.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Incognito" => "시크릿",
        "Guest" => "게스트",
        _ => return None,
    })
}
